use laravel::http::{Next, middleware};
use laravel::prelude::*;

#[middleware]
pub async fn example_middleware(request: Request, next: Next) -> Response {
    next.run(request).await
}

// @generated:begin ignibyte middleware
mod csp;
mod one_session;
pub use csp::content_security_policy;
pub use one_session::one_at_a_time;
// @generated:end

// @generated:begin ignibyte own-middleware
pub mod served;
pub mod server_timing;
// @generated:end

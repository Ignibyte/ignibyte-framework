mod handle_inertia_requests;

use laravel::http::{Next, middleware};
use laravel::prelude::*;

pub use handle_inertia_requests::HandleInertiaRequests;

#[middleware]
pub async fn example_middleware(request: Request, next: Next) -> Response {
    next.run(request).await
}

// @generated:begin ignibyte middleware
mod csp;
mod history;
pub use csp::content_security_policy;
pub use history::encrypt_history;
// @generated:end

// @generated:begin ignibyte own-middleware
pub mod served;
pub mod server_timing;
// @generated:end

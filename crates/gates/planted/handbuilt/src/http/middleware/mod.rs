//! The starter has one middleware here; the second is extra.

#[middleware]
pub async fn example_middleware(request: Request, next: Next) -> Response {
    next.run(request).await
}

#[middleware] // caught: extra
pub async fn second(request: Request, next: Next) -> Response {
    next.run(request).await
}

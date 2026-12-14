use laravel::http::{Next, middleware};
use laravel::prelude::*;
use laravel::view;

/// A strict policy on every web response, with a nonce made per request: the
/// scripts and stylesheets `vite(...)` emits carry it, and nothing else runs.
/// No `'unsafe-inline'` and no `'unsafe-eval'` (Ignibyte's browser guard
/// fails a page that allows either), and nothing from another origin.
#[middleware]
pub async fn content_security_policy(request: Request, next: Next) -> Response {
    let nonce = laravel::str::random(32);

    view::use_csp_nonce(&nonce);

    let response = next.run(request).await;

    response.with_header(
        "content-security-policy",
        format!(
            "default-src 'self'; script-src 'nonce-{nonce}' 'strict-dynamic'; \
             style-src 'self' 'nonce-{nonce}'; img-src 'self' data:; font-src 'self'; \
             connect-src 'self'; object-src 'none'; base-uri 'self'; form-action 'self'; \
             frame-ancestors 'self'"
        ),
    )
}

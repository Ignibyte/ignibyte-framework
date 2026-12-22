//! The sign-in page of the planted app.

/// Where a guest is sent.
#[laravel::auth::page(login)]
pub async fn show() -> Drawn {
    page(SignInPage {})
}

/// Signs the user in.
pub async fn store() -> laravel::Result<Redirect> {
    Ok(Redirect::intended(desk::show, ()))
}

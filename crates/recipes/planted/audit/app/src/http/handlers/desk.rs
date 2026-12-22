//! A signed-in user's home, which is not the shell's own page.

/// What it is given.
fn given() -> Desk {
    Desk {}
}

/// Where a signed-in user is sent from a page for guests.
#[laravel::auth::page(home)]
#[tracing::instrument]
pub async fn show() -> Drawn {
    page(given())
}

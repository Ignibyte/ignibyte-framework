//! Services by hand: by each attribute, and registered in a builder.

use laravel::container::{bind, singleton};

pub struct Stripe;

#[singleton] // caught: elsewhere
async fn stripe() -> laravel::Result<Stripe> {
    Ok(Stripe)
}

#[bind] // caught: elsewhere
async fn fresh() -> laravel::Result<Stripe> {
    Ok(Stripe)
}

pub fn configure(app: Builder) -> Builder {
    app.with_services(|app| app.instance(Stripe)) // caught: elsewhere
}

/// A function of the name is no registration.
pub fn with_services() {}

//! Capabilities no recipe makes yet, by attribute, by derive and by impl.

use laravel::prelude::*;

#[job] // caught: elsewhere
pub struct SendReceipt;

#[derive(Clone, Queueable)] // caught: elsewhere
pub struct Reindex;

#[derive(Debug, Event)] // caught: elsewhere
pub struct Paid;

#[laravel::input] // caught: elsewhere
pub struct Search {
    pub q: String,
}

#[laravel::query] // caught: elsewhere
pub struct Filter {
    pub q: String,
}

#[cfg_attr(feature = "queue", derive(Clone), job)] // caught: elsewhere
pub struct Later;

#[schedule::tasks] // caught: elsewhere
fn by_hand(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
}

pub struct Billing;

impl laravel::ServiceProvider for Billing { // caught: elsewhere
    fn register(&self) {}
}

impl<T: Send> Middleware<T> for Billing { // caught: elsewhere
    fn name(&self) -> &'static str {
        "billing"
    }
}

impl std::fmt::Display for Billing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("billing")
    }
}

impl Billing {
    /// `impl Trait` in a signature implements nothing.
    pub fn each(&self) -> impl Iterator<Item = u8> {
        [1].into_iter()
    }
}

/// A macro that writes a listener is read like any other tokens.
macro_rules! listen {
    ($name:ident) => {
        #[listener] // caught: elsewhere
        pub async fn $name() {}
    };
}

listen!(on_paid);

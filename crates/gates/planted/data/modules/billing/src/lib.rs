//! A module that uses its own models, and another's.

pub mod models;

use crate::models::Invoice;

/// Its own, by its own crate's name too.
pub fn own() -> Invoice {
    billing::models::Invoice::default()
}

/// Another module's.
pub fn other() {
    macro_rules! hidden {
        () => {
            stock::models::Item::query() // caught: foreign
        };
    }
}

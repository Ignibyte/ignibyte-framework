//! Kani's proofs of the pure code the recipes write into an app.
//!
//! Each module takes in a recipe's template as it is, so what is proved is
//! what every app is given: an app's own copy is held to the template by its
//! `generated` check. `ledger` alone is of our own command, `crates/platform`. Nothing here is built but by `bin/proofs.sh`.

#[cfg(kani)]
pub mod blocks;
#[cfg(kani)]
pub mod clock;
#[cfg(kani)]
pub mod crud;
#[cfg(kani)]
pub mod dashboards;
#[cfg(kani)]
pub mod feeds;
#[cfg(kani)]
pub mod ledger;
#[cfg(kani)]
pub mod live;
#[cfg(kani)]
pub mod marks;
#[cfg(kani)]
pub mod members;
#[cfg(kani)]
pub mod page;
#[cfg(kani)]
pub mod roles;
#[cfg(kani)]
pub mod schedules;

//! The contract pins of `ignibyte-recipes` (CONSTITUTION §7): each holds a
//! recipe's output, a refusal or the catalog to what is committed. They run
//! the built `ignibyte` on a copy of a small Laravel Rust app.

mod audit;
mod catalog;
mod dry_run;
mod golden;
mod guard;
mod look;
mod module;
mod part;
mod product;
mod recheck;
mod regenerate;
mod role;
mod rule;
mod shell;
mod specs;
mod support;
mod surface;
mod trace;
mod wall;
mod withdrawn;
mod workflow;

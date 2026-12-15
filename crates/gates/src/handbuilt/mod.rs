//! The hand-built detector. An app grows a capability only through its
//! recipe, and Laravel Rust marks a capability in source: an attribute
//! (`#[model]`, `#[command]`, `#[middleware]`, `#[laravel::input]`, …), a
//! derive (`Event`, `Mailable`, `Queueable`), an impl (`ServiceProvider`,
//! `Middleware`), a call (`with_services`), or a function a route names as its handler. Every mark
//! in a `.rs` file under `src/` or `modules/*/src/` must sit in a file a recipe wrote for it,
//! or in a file of Laravel's starter that has it. It fails:
//!
//! - `elsewhere`: a mark in a file that is neither;
//! - `extra`: more of a mark in a starter file than the starter has.
//!
//! Which marks a recipe's files may hold is the recipe's `marks`
//! (`ignibyte_recipes::makers`), and which files a recipe wrote is the
//! written set. A route's handler is read from the app's `surface.jsonl`,
//! which the gate's `surface` lane holds to the app; with no such file,
//! handlers are not judged. The walk is over tokens, so a mark inside a
//! `macro_rules!` body is seen like any other. The planted cases are
//! `planted/handbuilt/`.

mod check;
mod finding;
mod marks;
mod starter;

pub use self::check::check;
pub use self::finding::Finding;
pub use self::finding::Rule;

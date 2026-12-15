//! The data detector (CONSTITUTION §14: a module touches only its own
//! tables, through its models). Laravel's models hold the connection, so
//! the boundary is crossed in two ways, and the detector names both in
//! every `.rs` file under `src/` and `modules/*/src/`:
//!
//! - `foreign`: code names another module's `models`, or hides that it
//!   does by a glob of the module's root or another name for it;
//! - `raw`: code reaches a table by its text, with `db::query!`,
//!   `db::raw!` or `db::table`, or takes hold of a connection, which can.
//!   No model answers for either.
//!
//! The app's own tables are its own the same way: a module cannot name
//! them at all, since it does not depend on the app. A migration and a
//! seeder are outside `src/` and are not judged. The walk is over tokens,
//! so a macro's body is seen too. The planted cases are `planted/data/`.

mod check;
mod finding;

pub use self::check::check;
pub use self::finding::Finding;
pub use self::finding::Rule;

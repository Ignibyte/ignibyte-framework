//! Releases of an engine side by side, each in a folder named by its commit, and one way to run
//! a program of exactly one of them.
//!
//! Which release is the project's own word, by `ignibyte-project`, or the caller's. `PATH` is
//! never asked, and no other release stands in for one that is missing. Every program of the
//! release is held to its document by its bytes before any of them starts.

pub mod files;
mod install;
mod prefix;
mod release;
mod remove;
mod resolve;
mod work;

pub use install::hold;
pub use install::install;
pub use prefix::Prefix;
pub use prefix::Unsound;
pub use release::Release;
pub use remove::remove;
pub use resolve::Pair;
pub use resolve::diverted;
pub use resolve::here;
pub use resolve::hook;
pub use resolve::hooked;
pub use resolve::resolve;

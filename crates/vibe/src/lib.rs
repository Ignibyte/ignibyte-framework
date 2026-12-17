//! The rebuild of a page built by hand. A draft is one HTML file with any
//! element and any Tailwind class; what comes out is a page that stands in
//! the app's layout and holds the library's components alone, and each element
//! the draft names as a component of the app's own.
//!
//! Each element is decided by rules, from its tag, its classes and what it
//! holds, so one draft always gives one page. What no rule takes is a
//! [`Fault`], with its line and what to do there.
//!
//! [`likeness`] then holds the page to its draft, from what a browser measured
//! of each.
//!
//! Nothing here reads a file: `ignibyte` does that, and writes what
//! [`rebuild`] gives it.

mod classes;
mod controls;
mod draft;
mod fault;
pub mod likeness;
mod own;
mod page;
mod pieces;
mod placed;
mod read;
mod rules;
mod words;

pub use self::fault::Fault;
pub use self::own::Own;
pub use self::page::Rebuilt;
pub use self::page::drawable;
pub use self::page::rebuild;
pub use self::placed::Given;
pub use self::placed::Placed;

//! The rebuild of a page built by hand. A draft is one TSX file with any
//! element and any Tailwind class; what comes out is a page that stands in
//! the app's layout and holds the library's components alone, with each block
//! that has code in it as a component of its own.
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
mod draft;
mod fault;
mod icons;
mod library;
mod lift;
pub mod likeness;
mod node;
mod page;
mod read;
mod rules;

pub use self::fault::Fault;
pub use self::icons::icon_component;
pub use self::icons::icons;
pub use self::icons::is_icon;
pub use self::icons::near;
pub use self::library::Takes;
pub use self::library::library;
pub use self::page::Given;
pub use self::page::Part;
pub use self::page::Placed;
pub use self::page::Rebuilt;
pub use self::page::rebuild;

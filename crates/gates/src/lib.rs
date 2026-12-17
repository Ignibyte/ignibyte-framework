//! The detectors the gate runs on an app's tree.
//!
//! Each detector reads the tree and names what the recipes did not make:
//! [`markup`] names markup outside the app's views, [`scaffold`] a file
//! no recipe wrote in a folder only recipes write, and [`handbuilt`] a
//! capability in a file no recipe wrote for it, [`data`] a table
//! reached from outside the module that owns it, and [`views`] a template that
//! does not compile, reads what nothing gives it, or gives a component what it does
//! not take. A detector reports; it
//! never writes. The two that read templates read them through `ignibyte-views`. The
//! `ignibyte-gates` binary runs one over a root.
//!
//! Each keeps its planted violations in the tree (CONSTITUTION §0):
//! `planted/markup/` for the first, for the second the module recipe's
//! golden app, planted in the pin, `planted/handbuilt/` for the
//! third, `planted/data/` for the fourth, and `planted/views/` for the fifth. The `pins` target runs them.
//!
//! The crate reads `ignibyte-recipes`; the recipes never read it.

pub mod data;
mod error;
pub mod files;
pub mod handbuilt;
pub mod markup;
pub mod scaffold;
pub mod views;

pub use self::error::Error;

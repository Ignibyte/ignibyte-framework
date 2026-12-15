//! The detectors the gate runs on an app's tree.
//!
//! Each detector reads the tree and names what the recipes did not make:
//! [`markup`] names markup outside the React frontend, [`scaffold`] a file
//! no recipe wrote in a folder only recipes write, and [`handbuilt`] a
//! capability in a file no recipe wrote for it, and [`data`] a table
//! reached from outside the module that owns it. A detector reports; it
//! never writes. The `ignibyte-gates` binary runs one over a root.
//!
//! Each keeps its planted violations in the tree (CONSTITUTION §0):
//! `planted/markup/` for the first, for the second the crud recipe's
//! golden app, planted in the pin, `planted/handbuilt/` for the
//! third, and `planted/data/` for the fourth. The `pins` target runs them.
//!
//! The crate reads `ignibyte-recipes`; the recipes never read it.

pub mod data;
mod error;
pub mod files;
pub mod handbuilt;
pub mod markup;
pub mod scaffold;

pub use self::error::Error;

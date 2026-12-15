//! The detectors the gate runs on an app's tree.
//!
//! Each detector reads the tree and names what the recipes did not make:
//! [`markup`] names markup outside the React frontend, and [`scaffold`] a
//! file no recipe wrote in a folder only recipes write. A detector reports;
//! it never writes. The `ignibyte-gates` binary runs either over a root.
//!
//! Each keeps its planted violations in the tree (CONSTITUTION §0):
//! `planted/markup/` for the first, and for the second the crud recipe's
//! golden app, planted in the pin. The `pins` target runs both.
//!
//! The crate reads `ignibyte-recipes`; the recipes never read it.

mod error;
pub mod files;
pub mod markup;
pub mod scaffold;

pub use self::error::Error;

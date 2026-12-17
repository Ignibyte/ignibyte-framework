//! The scaffold detector. An app's pages, components, layouts, cruds and
//! specs are what an agent learns from, so every file in the folders only
//! recipes write must be one a recipe writes. It fails:
//!
//! - `unwritten`: a file no recipe writes, generated or seam;
//! - `marked`: a file holding an `@generated` header line that no recipe
//!   generates, a seam among them;
//! - `regionless`: a layout whose regions no page could fill, or no visit
//!   replace, whoever owns the layout.
//!
//! The written set is `ignibyte_recipes::written`: the plans `ignibyte
//! regenerate --check` reads. A seam's text is the app's. A generated
//! file's text, and the presence of every file in the set, are the `drift`
//! lane's to judge. The pin plants each rule in a copy of the module
//! recipe's golden app.

mod check;
mod finding;

pub use self::check::check;
pub use self::finding::Finding;
pub use self::finding::Rule;

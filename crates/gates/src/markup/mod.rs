//! The markup detector. Markup lives only in the React frontend, in the
//! component library (CONSTITUTION §14), so it fails:
//!
//! - `tag`: a string literal in a `.rs` file under the app's `src/` that
//!   holds an HTML tag (`literal.rs` walks every token, macro bodies
//!   included; `tag.rs` says what a tag is);
//! - `tsx`: a `.tsx` or `.jsx` file outside `resources/js/`;
//! - `template`: a `.html` or `.htm` file outside `resources/views/`,
//!   where Laravel keeps the one document every page loads in.
//!
//! What a page under `resources/js/pages/` may write is the lint's to
//! judge (the shell recipe's page rules), not this detector's. The planted
//! cases are `planted/markup/`, which the `pins` target holds to their
//! `caught:` marks.

mod check;
mod finding;
mod literal;
mod tag;

pub use self::check::check;
pub use self::finding::Finding;
pub use self::finding::Rule;

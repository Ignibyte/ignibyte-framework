//! The markup detector. Markup lives only in the app's templates,
//! under `resources/views/` (CONSTITUTION §14), so it fails:
//!
//! - `tag`: a string literal in a `.rs` file under the app's `src/` that
//!   holds an HTML tag (`literal.rs` walks every token, macro bodies
//!   included; `tag.rs` says what a tag is);
//! - `tsx`: a `.tsx` or `.jsx` file, wherever it is;
//! - `template`: a `.html` or `.htm` file outside `resources/views/`.
//!
//! The planted cases are `planted/markup/`, which the `pins` target holds to their
//! `caught:` marks.

mod check;
mod finding;
mod literal;
mod tag;

pub use self::check::check;
pub use self::finding::Finding;
pub use self::finding::Rule;

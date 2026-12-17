//! The markup detector. Markup lives only in the app's templates,
//! under `resources/views/` (CONSTITUTION §14), so it fails:
//!
//! - `tag`: a string literal in a `.rs` file under the app's `src/` that
//!   holds an HTML tag (`literal.rs` walks every token, macro bodies
//!   included; `tag.rs` says what a tag is);
//! - `tsx`: a `.tsx` or `.jsx` file, wherever it is;
//! - `template`: a `.html` or `.htm` file outside `resources/views/`;
//! - `safe`: a value printed as markup: `|safe` or `autoescape` in a template,
//!   `Html::raw`, `.with_html` or `from_safe_string` in Rust;
//! - `bare`: a value a template prints in a tag with no quotes around it, or
//!   JSON in the double quotes it would end;
//! - `expression`: a value printed into what the browser runs: a script, a
//!   stylesheet, an `on…` attribute or an expression of Tessera's. A
//!   component's data alone may be given so, whole and as JSON:
//!   `data-signals='{{ value|tojson }}'`.
//!
//! The planted cases are `planted/markup/`, which the `pins` target holds to their
//! `caught:` marks.

mod check;
mod finding;
mod literal;
mod tag;
mod template;

pub use self::check::check;
pub use self::finding::Finding;
pub use self::finding::Rule;

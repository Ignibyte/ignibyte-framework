//! The views detector: each template compiles, and reads only what it is
//! given. `MiniJinja` finds a name it is not given as a page is drawn, so this
//! finds it before. It fails:
//!
//! - `broken`: a template that does not compile;
//! - `absent`: a template a page, a mail or another template names, and the app
//!   has not;
//! - `ungiven`: a name a template reads, its layout and what it includes with
//!   it, that nothing gives it;
//! - `taken`: a page's field with a name every page is given, which it would
//!   hide from the layout;
//! - `loose`: a call of `view` outside `src/page/`, whose values nothing holds
//!   to its template;
//! - `keyless`: a form view that does not send a form's keys;
//! - `unsaid`: a form view that draws nothing that says which fields changed;
//! - `nowhere`: a form that posts, or a cancel link that goes, to a written
//!   address that no route of the committed `surface.jsonl` answers. A value in
//!   it stands for one segment, and an address that is wholly a value is not
//!   judged: a recipe builds it from the routes it writes.
//!
//! What a page is given is the fields of the struct its handler answers with
//! (`impl Page for …`, whose `VIEW` names the template), and those of `Shared`,
//! which every page has. A mail is given the fields of its struct. A template
//! nobody names is a part: what it reads is held where it is included, and a
//! macro's names are its own parameters. The planted cases are
//! `planted/views/`.

mod address;
mod check;
mod drawn;
mod finding;
mod given;
mod names;

pub use self::check::check;
pub use self::finding::Finding;
pub use self::finding::Rule;

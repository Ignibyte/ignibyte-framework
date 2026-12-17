//! How an app's templates are read: the pieces of one ([`template`]), what a
//! component says it may be given ([`component`]), what a template gives it
//! ([`call`]), the regions of a layout ([`layout`]), and the icons there are
//! ([`icons`]).
//!
//! Text in and text out: no file is read here, and nothing is written. The
//! recipes compose a page with it, and the detectors hold a page to it.

pub mod call;
mod code;
pub mod component;
pub mod icons;
pub mod layout;
pub mod template;

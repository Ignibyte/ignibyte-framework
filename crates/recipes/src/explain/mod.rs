//! The pages of `docs/` an agent writes, held to the files they explain.
//!
//! A section names its files with a hash of each ([`page`]). When a file
//! changes, each section that names it is owed new words: ones it did not say
//! of the bytes before ([`judge`], by the law in `rustal_wf::beside`). What a
//! page may explain, and what a recipe writes of itself, is [`cover`]'s.
//!
//! `docs/wiki.md` is no such page: `ignibyte surface` writes it.

mod command;
mod cover;
mod hold;
mod judge;
pub(crate) mod page;
mod seen;
mod state;
mod verdict;
mod words;

pub(crate) use self::command::check;
pub(crate) use self::command::record;
pub(crate) use self::hold::CHECK;
pub(crate) use self::hold::held;
pub(crate) use self::judge::Owed;
pub(crate) use self::state::observe;
pub(crate) use self::verdict::Depth;
pub(crate) use self::verdict::Verdict;
pub(crate) use self::verdict::verdict;
pub(crate) use self::words::counted;

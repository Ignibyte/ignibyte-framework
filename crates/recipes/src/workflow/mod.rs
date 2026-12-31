//! `ignibyte wf`: one change worked from plan to complete. The laws are
//! `rustal_wf`'s. This is the shell: it reads the app and its repository,
//! runs each phase's checks, and writes the record.

mod after;
mod calls;
pub(crate) mod git;
mod guard;
mod pack;
mod phases;
pub(crate) mod replay;
mod review;
pub(crate) mod seen;
pub(crate) mod store;
mod wall;
mod work;

pub(crate) use self::after::after;
pub(crate) use self::git::FIRST;
pub(crate) use self::guard::guard;
pub(crate) use self::pack::current;
pub(crate) use self::pack::make;
pub(crate) use self::pack::plan;
pub(crate) use self::review::Given;
pub(crate) use self::review::stood;
pub(crate) use self::review::unfounded;
pub(crate) use self::wall::wall;
pub(crate) use self::work::abandon;
pub(crate) use self::work::ask;
pub(crate) use self::work::decide;
pub(crate) use self::work::note;
pub(crate) use self::work::pass;
pub(crate) use self::work::reopen;
pub(crate) use self::work::start;
pub(crate) use self::work::status;

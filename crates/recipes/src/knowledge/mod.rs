//! What a change must know of the app before it is planned.
//!
//! `ignibyte wf read` prints the app's own passages by their addresses ([`address`],
//! [`source`], [`page`]). The hooks of a client tell which of them came back to the
//! agent that asked ([`hear`], [`report`], [`deliver`]). A spec's `[[decision]]`s cite
//! them ([`decision`]), and `ignibyte wf pass` holds a plan whose decisions did not
//! follow what they cite, or do not agree with it ([`scope`], [`mod@judge`], [`applied`]).
//! From a commit, the wall reads the same out of git ([`replay`]).

mod address;
mod applied;
mod command;
mod command_line;
mod decision;
mod deliver;
mod drafts;
mod hear;
mod judge;
mod log;
mod number;
mod open;
mod page;
mod payload;
mod plan;
mod replay;
mod report;
mod scope;
mod source;
mod toml_lines;

pub(crate) use self::address::Address;
pub(crate) use self::applied::idle;
pub(crate) use self::command::Asked;
pub(crate) use self::command::read;
pub(crate) use self::decision::Because;
pub(crate) use self::decision::Decision;
pub(crate) use self::decision::problems;
pub(crate) use self::hear::Heard;
pub(crate) use self::hear::after;
pub(crate) use self::hear::before;
pub(crate) use self::hear::refused;
pub(crate) use self::judge::judge;
pub(crate) use self::judge::standing;
pub(crate) use self::judge::waits;
pub(crate) use self::plan::Plan;
pub(crate) use self::replay::held;
pub(crate) use self::source::Found;
pub(crate) use self::source::Passage;
pub(crate) use self::source::Tree;

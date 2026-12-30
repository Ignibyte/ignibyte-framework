//! The workflow engine's core: the laws a run of one change keeps, and the
//! chained record that shows it kept them.
//!
//! Nothing here reads a file, a clock or a process. `ignibyte wf` does that,
//! asks this crate whether what it saw may be recorded, and writes the line.
//! A record is read back through the same laws, so one that breaks them is
//! refused whoever wrote it.
//!
//! The laws of a run, of who may write what, of which bytes a page's words
//! explain and of what a decision followed are proved by Kani, in the
//! `proofs` module beside each (`bin/proofs.sh`). [`Area::of`] and the
//! [`Log`]'s chain are not: the recipes' pins hold those.

mod area;
mod broken;
mod counting;
mod digest;
mod event;
mod explained;
mod informed;
mod log;
mod phase;
mod run;

pub use self::area::Area;
pub use self::area::GAPS;
pub use self::broken::Broken;
pub use self::counting::Counting;
pub use self::digest::digest;
pub use self::event::Draft;
pub use self::event::Event;
pub use self::event::Held;
pub use self::event::Passage;
pub use self::event::Piece;
pub use self::event::Said;
pub use self::explained::Moment;
pub use self::explained::beside;
pub use self::explained::since;
pub use self::informed::Instant;
pub use self::informed::Standpoint;
pub use self::informed::standpoint;
pub use self::log::Log;
pub use self::phase::Phase;
pub use self::run::Run;
pub use self::run::Standing;

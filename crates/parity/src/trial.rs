//! Disposable copies of this repository's trial, for a comparison to run in.
//!
//! A [`fixture::Fixture`] says what a copy starts from. A set is a folder under the
//! checkout's `var/tmp/` with one build of the trial at the fixture's commit, with the
//! files the fixture lays over it, and each copy in
//! it has a PostgreSQL instance, a role, a database, a storage, a mail folder, a clock and
//! users of its own. The instance is a container with no network, reached by a socket in
//! the copy's folder.
//!
//! Nothing is written to, stopped or removed before [`owned::judge`] has held every fact
//! due of it to the copy's record. What it does not hold is left as it is, and told.
//!
//! [`command`] is the command line, `ignibyte-parity trial`.

mod build;
mod cases;
pub mod changed;
pub mod command;
mod copy;
pub mod effects;
pub mod fixture;
pub mod instance;
pub mod mail;
mod measured;
pub mod owned;
pub mod process;
mod record;
pub mod round;
pub mod scan;
mod set;
pub mod snapshot;
mod text;

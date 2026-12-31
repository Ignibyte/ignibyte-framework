//! What a comparison of two engines stands on.
//!
//! A [`profile::Profile`] says what an engine's comparison reads. [`freeze`] reads it from
//! Git objects, with no checkout, and gives a [`manifest::Manifest`]: every file by its
//! hash, each case with the files it reaches, and by name each input nobody has supplied.
//! [`compare`] says which cases of one manifest lost their inputs in another. Neither runs
//! what it reads, and neither says that a case passes.
//!
//! [`trial`] makes the place a comparison may run in: copies of this repository's trial at
//! the frozen commit, each with a database, a storage and a clock of its own, which are
//! removed again. On them it runs the cases of this repository's own manifest, once, and
//! [`results`] is what is kept of a run, whatever engine it is of.
//!
//! [`workflow`] is the other thing two engines are held to each other by: a run of one
//! change, from its plan to its end.
//!
//! [`receipt`] says what a gate of this repository is enough for, and what each of its
//! proofs leaves out.
//!
//! The `ignibyte-parity` binary runs them all. The profile and the manifest of this
//! repository's own trial are in `profiles/` and `golden/`; the `pins` target makes the
//! second again, and holds the refusals to the planted cases.

pub mod compare;
mod digest;
mod error;
pub mod freeze;
mod git;
mod imports;
pub mod join;
pub mod manifest;
pub mod output;
mod overlay;
pub mod plain;
pub mod profile;
pub mod receipt;
pub mod results;
pub mod trial;
pub mod workflow;

pub use self::error::Error;

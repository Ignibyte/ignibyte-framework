//! What a comparison of two engines stands on.
//!
//! A [`profile::Profile`] says what an engine's comparison reads. [`freeze`] reads it from
//! Git objects, with no checkout, and gives a [`manifest::Manifest`]: every file by its
//! hash, each case with the files it reaches, and by name each input nobody has supplied.
//! [`compare`] says which cases of one manifest lost their inputs in another. Neither runs
//! what it reads, and neither says that a case passes.
//!
//! The `ignibyte-parity` binary runs both. The profile and the manifest of this
//! repository's own trial are in `profiles/` and `golden/`; the `pins` target makes the
//! second again, and holds the refusals to the planted cases.

pub mod compare;
mod digest;
mod error;
pub mod freeze;
mod git;
mod imports;
pub mod manifest;
pub mod output;
mod overlay;
pub mod profile;

pub use self::error::Error;

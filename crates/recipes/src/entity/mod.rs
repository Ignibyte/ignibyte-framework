//! The `entity` recipe. `make` is its commands, `spec` reads and refuses a
//! spec, `diff` finds an alter's steps, and `emit` gives each template its
//! text.

mod diff;
mod emit;
mod guard;
mod make;
mod rule;
mod shown;
mod spec;

pub(crate) use diff::Drops;
pub(crate) use make::{make, planned, regenerate, specs, version};
pub(crate) use spec::{Arguments, Field, Shared, Spec, Type, array, list, nav_problems, quote};

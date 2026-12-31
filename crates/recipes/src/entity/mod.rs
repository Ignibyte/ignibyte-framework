//! The `entity` recipe. `make` is its commands, `spec` reads and refuses a
//! spec, `diff` finds an alter's steps, and `emit` gives each template its
//! text.

mod diff;
mod emit;
mod file;
mod guard;
mod make;
mod public;
mod referred;
mod rule;
mod shown;
mod spec;

pub(crate) use diff::Drops;
pub(crate) use emit::{Enumeration, bounded, enum_name, enumeration, unique_name};
pub(crate) use file::{is_files, kilobytes};
pub(crate) use guard::Write;
pub(crate) use make::{make, migrations, newest, planned, regenerate, specs, version};
pub(crate) use referred::MOST;
pub(crate) use rule::{ADDRESS, Limit, Needs};
pub(crate) use spec::{
    Arguments, Example, Field, MAX_IDENTIFIER, OnDelete, Shared, Spec, Type, array, field_lines,
    fields, fields_text, list, nav_problems, quote,
};

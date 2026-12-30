//! What a run's spec says, as far as what it rests on is judged by it.

use std::path::Path;

use crate::error::Error;
use crate::knowledge::decision::Decision;
use crate::specs;

/// The spec of a run.
#[derive(Clone, Debug, Default)]
pub(crate) struct Plan {
    /// The capabilities it is for.
    pub(crate) capabilities: Vec<String>,
    /// The commands it makes its parts with.
    pub(crate) recipes: Vec<String>,
    /// The checks its own requirements are held by.
    pub(crate) checks: Vec<String>,
    /// Whether it answers who sees the change or who changes it.
    pub(crate) says_who: bool,
    /// What it decides.
    pub(crate) decisions: Vec<Decision>,
}

/// The spec of the run `name` of the app at `root`; an empty one while there is
/// none.
///
/// # Errors
///
/// [`Error::Specs`] when a spec is refused.
pub(crate) fn of(root: &Path, name: &str) -> Result<Plan, Error> {
    Ok(specs::plan(root, name)?.unwrap_or_default())
}

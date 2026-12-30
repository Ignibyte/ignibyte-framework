//! The `workflow` recipe: the hooks by which each client asks the guard.

use std::path::Path;

use crate::catalog;
use crate::engine;
use crate::engine::Mode;
use crate::engine::Planned;
use crate::error::Error;
use crate::outputs;

/// What a hook's file holds when the recipe wrote it.
const MARK: &str = "ignibyte wf guard";

/// `ignibyte make:workflow`.
///
/// # Errors
///
/// [`Error::Refused`] when the app has a file of the recipe's, and what
/// [`engine::apply`] returns.
pub(crate) fn make(root: &Path, mode: Mode) -> Result<Vec<String>, Error> {
    let plan = plan()?;
    // A region is put into a file the app has.
    for planned in plan.iter().filter(|one| one.region.is_none()) {
        if engine::read(&root.join(&planned.path))?.is_some() {
            return Err(Error::Refused(format!(
                "`{}` exists, which `make:workflow` would write; move what it holds to the \
                 client's own settings and remove it, or run `ignibyte regenerate` when the \
                 recipe wrote it",
                planned.path
            )));
        }
    }
    engine::apply(root, &plan, mode)
}

/// What `regenerate` writes for the hooks: both, when the app has either of
/// them from the recipe.
///
/// # Errors
///
/// [`Error::Io`] when a file cannot be read.
pub(crate) fn current(root: &Path) -> Result<Vec<Planned>, Error> {
    let plan = plan()?;
    for planned in &plan {
        if engine::read(&root.join(&planned.path))?.is_some_and(|text| text.contains(MARK)) {
            return Ok(plan);
        }
    }
    Ok(Vec::new())
}

/// Whether the app's file `path` is one of the recipe's, as it writes it.
///
/// # Errors
///
/// [`Error::Io`] when the file cannot be read.
pub(crate) fn writes(root: &Path, path: &str) -> Result<bool, Error> {
    let plan = plan()?;
    let Some(own) = plan
        .iter()
        .find(|one| one.path == path && one.region.is_none())
    else {
        return Ok(false);
    };
    Ok(engine::read(&root.join(path))?.as_ref() == Some(&own.text))
}

/// The recipe's files.
pub(crate) fn plan() -> Result<Vec<Planned>, Error> {
    let recipe = catalog::recipe("workflow")?;
    recipe
        .outputs
        .iter()
        .map(|output| outputs::planned(&recipe, output))
        .collect()
}

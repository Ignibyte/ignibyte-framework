//! The specs that are one file each in a folder of their own: a page's, a
//! component's and a layout's. They are read the same way, and refused in
//! the same words.

use std::path::Path;

use serde::de::DeserializeOwned;

use crate::engine;
use crate::error::Error;
use crate::rules;

/// A spec with a name, which is its file's stem in snake case.
pub(crate) trait Record: DeserializeOwned {
    /// The name, in Pascal case.
    fn name(&self) -> &str;

    /// What in the spec is refused, one line each.
    fn problems(&self) -> Vec<String>;
}

/// Every spec in `folder` whose file ends in `suffix`, with its path, in
/// path order.
///
/// # Errors
///
/// [`Error::Specs`] naming every spec that is not the format, is refused,
/// or whose file is not its name.
pub(crate) fn load<R: Record>(
    root: &Path,
    folder: &str,
    suffix: &str,
) -> Result<Vec<(String, R)>, Error> {
    let mut out = Vec::new();
    let mut problems = Vec::new();
    for stem in engine::stems(&root.join(folder), suffix)? {
        let path = format!("{folder}/{stem}{suffix}");
        let text = engine::read(&root.join(&path))?.unwrap_or_default();
        let spec: R = match toml::from_str(&text) {
            Ok(spec) => spec,
            Err(error) => {
                problems.push(format!("{path}: {}", error.message()));
                continue;
            }
        };
        let found = spec.problems();
        let file = rules::snake(spec.name());
        if found.is_empty() && file != stem {
            problems.push(format!(
                "{path}: `name` is `{}`, whose spec is `{folder}/{file}{suffix}`",
                spec.name()
            ));
        }
        problems.extend(found.into_iter().map(|line| format!("{path}: {line}")));
        out.push((path, spec));
    }
    if problems.is_empty() {
        Ok(out)
    } else {
        Err(Error::Specs(problems))
    }
}

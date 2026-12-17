//! The specs that are one file each in a folder of their own: a role's, a
//! part's and a capability's. They are read the same way, and refused in
//! the same words.

use std::path::Path;

use serde::de::DeserializeOwned;

use crate::catalog::Kind;
use crate::engine;
use crate::engine::Planned;
use crate::error::Error;
use crate::rules;

/// The longest name a part has.
const LONGEST: usize = 30;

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

/// Refuses when a seam of `plan`, which `command` would write once, exists.
///
/// # Errors
///
/// [`Error::Refused`] naming the file, and [`Error::Io`] when it cannot be
/// read.
pub(crate) fn absent(root: &Path, command: &str, plan: &[Planned]) -> Result<(), Error> {
    for planned in plan.iter().filter(|planned| planned.kind == Kind::Seam) {
        if engine::read(&root.join(&planned.path))?.is_some() {
            return Err(Error::Refused(format!(
                "`{}` exists, which `{command}` would write; choose another name",
                planned.path
            )));
        }
    }
    Ok(())
}

/// What a name and the line about it are refused for.
pub(crate) fn named(what: &str, name: &str, about: &str) -> Vec<String> {
    let mut out = Vec::new();
    if !rules::is_pascal(name) || name.len() > LONGEST {
        out.push(format!(
            "`{name}` is not a {what}'s name: Pascal case, at most {LONGEST} letters"
        ));
    }
    if about.trim().is_empty() || about.chars().any(char::is_control) || about.contains("*/") {
        out.push(format!(
            "a {what} needs `about`, one line saying what it is for"
        ));
    }
    out
}

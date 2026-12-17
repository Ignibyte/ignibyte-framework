//! Rendering a recipe's templates, and formatting the Rust they give.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::process::{Command, Stdio};

use minijinja::{Environment, UndefinedBehavior};
use serde::Serialize;

use crate::catalog::Recipe;
use crate::error::Error;

/// What the name of a template ends in that is given values.
const GIVEN: &str = ".tmpl";

/// Renders `recipe`'s template `name` with `context`. A name the context
/// lacks is an error, never an empty string.
///
/// # Errors
///
/// [`Error::Recipe`] when the template is missing or does not render: a
/// fault in the recipe.
pub(crate) fn template(
    recipe: &Recipe,
    name: &str,
    context: &impl Serialize,
) -> Result<String, Error> {
    let fault = |error: &dyn std::fmt::Display| {
        Error::Recipe(format!("recipes/{}/templates/{name}: {error}", recipe.id))
    };
    let text = recipe
        .template(name)
        .ok_or_else(|| fault(&"it does not exist"))?;
    let mut environment = Environment::new();
    environment.set_undefined_behavior(UndefinedBehavior::Strict);
    environment.set_trim_blocks(true);
    environment.set_lstrip_blocks(true);
    environment.set_keep_trailing_newline(true);
    environment
        .add_template(name, text)
        .map_err(|error| fault(&error))?;
    // It may include another of its recipe's.
    let others = recipe.templates.iter().filter(|(other, _)| *other != name);
    for (other, text) in others.filter(|(other, _)| other.ends_with(GIVEN)) {
        environment
            .add_template(other, text)
            .map_err(|error| fault(&error))?;
    }
    let template = environment
        .get_template(name)
        .map_err(|error| fault(&error))?;
    template.render(context).map_err(|error| fault(&error))
}

/// An output's path: `pattern` with each `{{ name }}` filled from `names`.
/// A name `names` lacks is an error, never an empty string.
///
/// # Errors
///
/// [`Error::Recipe`] when the pattern does not render: a fault in the
/// recipe's `recipe.toml`.
pub(crate) fn path(
    recipe: &Recipe,
    pattern: &str,
    names: &[(&str, &str)],
) -> Result<String, Error> {
    let mut environment = Environment::new();
    environment.set_undefined_behavior(UndefinedBehavior::Strict);
    let names: BTreeMap<&str, &str> = names.iter().copied().collect();
    environment.render_str(pattern, names).map_err(|error| {
        Error::Recipe(format!(
            "recipes/{}/recipe.toml: the path `{pattern}`: {error}",
            recipe.id
        ))
    })
}

/// `source`, a Rust file, as rustfmt lays it out in the 2024 style edition.
///
/// # Errors
///
/// [`Error::Recipe`] when `rustfmt` cannot be run, or refuses the source:
/// a recipe rendered Rust that does not parse.
pub(crate) fn rustfmt(path: &str, source: &str) -> Result<String, Error> {
    let fault = |reason: String| Error::Recipe(format!("rustfmt on {path}: {reason}"));
    let mut child = Command::new("rustfmt")
        .args(["--edition", "2024", "--emit", "stdout"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| fault(format!("it cannot be run: {error}")))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(source.as_bytes())
            .map_err(|error| fault(error.to_string()))?;
    }
    let output = child
        .wait_with_output()
        .map_err(|error| fault(error.to_string()))?;
    if !output.status.success() {
        return Err(fault(
            String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        ));
    }
    String::from_utf8(output.stdout).map_err(|error| fault(error.to_string()))
}

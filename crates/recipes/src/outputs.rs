//! What an output of a recipe comes to in an app: a file made from its template
//! and what the template is given, or one that is the same in every app.

use std::path::Path;

use serde::Serialize;

use crate::catalog::{Kind, Output, Recipe};
use crate::engine::{Anchor, Planned};
use crate::error::Error;
use crate::render;

/// One output of `recipe` that is the same for every app, planned: a
/// template written as it is (a Rust one through rustfmt), a region's
/// lines, or a wire's line with its anchor.
///
/// # Errors
///
/// [`Error::Recipe`] for an output with neither a template nor a text, and
/// what [`render::rustfmt`] returns.
pub(crate) fn planned(recipe: &Recipe, output: &Output) -> Result<Planned, Error> {
    let fault = |what: &str| {
        Error::Recipe(format!(
            "recipes/{}/recipe.toml: the output `{}` {what}",
            recipe.id, output.id
        ))
    };
    let text = match (&output.template, &output.text) {
        (Some(name), _) => {
            let text = recipe
                .template(name)
                .ok_or_else(|| fault("names a template that does not exist"))?;
            if Path::new(&output.path)
                .extension()
                .is_some_and(|extension| extension == "rs")
            {
                render::rustfmt(&output.path, text)?
            } else {
                text.to_owned()
            }
        }
        (None, Some(text)) => text.clone(),
        (None, None) => return Err(fault("has neither `template` nor `text`")),
    };
    let anchor = match (&output.before, &output.after) {
        (Some(holds), _) => Some(Anchor {
            holds: holds.clone(),
            after: false,
        }),
        (None, Some(holds)) => Some(Anchor {
            holds: holds.clone(),
            after: true,
        }),
        (None, None) => None,
    };
    if output.kind == Kind::Region && output.region.is_none() {
        return Err(fault("is a region with no `region` name"));
    }
    Ok(Planned {
        path: output.path.clone(),
        kind: output.kind,
        recipe: recipe.id.clone(),
        text,
        region: output.region.clone(),
        anchor,
    })
}

/// One output rendered from its template with `context`, a Rust file
/// through rustfmt.
///
/// # Errors
///
/// What [`render::path`], [`render::template`] and [`render::rustfmt`]
/// return.
pub(crate) fn rendered(
    recipe: &Recipe,
    output: &Output,
    names: &[(&str, &str)],
    context: &impl Serialize,
) -> Result<Planned, Error> {
    let path = render::path(recipe, &output.path, names)?;
    let text = render::template(
        recipe,
        output.template.as_deref().unwrap_or_default(),
        context,
    )?;
    let rust = Path::new(&path)
        .extension()
        .is_some_and(|extension| extension == "rs");
    Ok(Planned {
        text: if rust {
            render::rustfmt(&path, &text)?
        } else {
            text
        },
        path,
        kind: output.kind,
        recipe: recipe.id.clone(),
        region: None,
        anchor: None,
    })
}

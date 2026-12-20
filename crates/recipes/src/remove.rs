//! `ignibyte remove:page`: an app lets one of its own pages go.
//!
//! The page's spec and its handler, a seam, are deleted; `regenerate` then
//! writes the routes, the nav and the handlers' module without it, and deletes
//! what was generated for it alone, its template first.

use std::fs;
use std::path::Path;

use crate::engine;
use crate::engine::Mode;
use crate::entity;
use crate::entity::Drops;
use crate::error::Error;
use crate::handwritten;
use crate::page;
use crate::product;

/// The folder of the handlers.
const HANDLERS: &str = "src/http/handlers";

/// The folder of the product model, which an app may not have.
const MODEL: &str = "product";

/// `ignibyte remove:page <Name>`: deletes the app's own page `name`, its spec
/// and its handler, and says how many of the handler's lines were written by
/// hand, then regenerates.
///
/// # Errors
///
/// [`Error::Refused`], writing nothing, when the app has no page of its own by
/// that name, when it lists the members, and when a capability of the product
/// model uses it; what [`entity::regenerate`] refuses, such as a block placed
/// on the page's path, with the spec and the handler put back; and
/// [`Error::Io`] when a file cannot be deleted or put back.
pub(crate) fn page(root: &Path, name: &str) -> Result<Vec<String>, Error> {
    let Some((spec, kebab, members)) = page::own(root, name)? else {
        return Err(Error::Refused(format!(
            "the app has no page of its own named `{name}`: a crud's page goes with its crud, and the \
             shell's stay"
        )));
    };
    if members {
        return Err(Error::Refused(format!(
            "`{spec}` lists the app's members, whose page of one member goes with it; it is not removed \
             by this command"
        )));
    }
    let used = format!("page:{kebab}");
    if root.join(MODEL).is_dir() {
        let model = product::model(root)?;
        let users: Vec<&str> = model
            .capabilities
            .iter()
            .filter(|(_, capability)| capability.uses.contains(&used))
            .map(|(_, capability)| capability.name.as_str())
            .collect();
        if !users.is_empty() {
            return Err(Error::Refused(format!(
                "`{used}` is used by {}: tell the product model first, then remove the page",
                users.join(", ")
            )));
        }
    }
    let stem = spec
        .rsplit('/')
        .next()
        .and_then(|file| file.strip_suffix(".page.toml"))
        .unwrap_or_default();
    let handler = format!("{HANDLERS}/{stem}.rs");
    let planned = entity::planned(root)?
        .into_iter()
        .find(|one| one.path == handler)
        .map(|one| one.text)
        .unwrap_or_default();
    let kept = [
        (spec.clone(), engine::read(&root.join(&spec))?),
        (handler.clone(), engine::read(&root.join(&handler))?),
    ];
    let mut lines = vec![delete(root, &spec)?];
    if let (_, Some(text)) = &kept[1] {
        let by_hand = handwritten::added(&planned, text);
        lines.push(format!(
            "{}, which had {by_hand} lines written by hand",
            delete(root, &handler)?
        ));
    }
    match entity::regenerate(root, Drops::Refused, None, Mode::Write) {
        Ok(more) => {
            lines.extend(more);
            Ok(lines)
        }
        // What still needs the page, such as a block placed on its path, keeps it.
        Err(error) => {
            for (path, text) in kept {
                if let Some(text) = text {
                    fs::write(root.join(&path), text)
                        .map_err(Error::io(format!("put back {path}")))?;
                }
            }
            Err(error)
        }
    }
}

/// Deletes the app's file `path`, and says so.
fn delete(root: &Path, path: &str) -> Result<String, Error> {
    fs::remove_file(root.join(path)).map_err(Error::io(format!("delete {path}")))?;
    Ok(format!("deleted {path}"))
}

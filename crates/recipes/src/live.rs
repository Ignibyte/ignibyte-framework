//! What a live part needs of the app, which the `block` recipe writes with the
//! first block or dashboard panel that is live: the stream, its pure core, the
//! model of a table's version, the event's template, and for each entity a live
//! part reads, a trigger on its table that adds one to the version in every
//! statement that writes it. A version is kept by the entity's name.

use std::path::Path;

use serde::Serialize;

use crate::block;
use crate::catalog::{self, Kind};
use crate::engine::{self, Planned};
use crate::entity;
use crate::error::Error;
use crate::module;
use crate::outputs;
use crate::page;
use crate::part;
use crate::rules;

/// The outputs of the `block` recipe that are the live parts', by the start of
/// their id.
pub(crate) const OUTPUTS: &str = "live";

/// Where an app's migrations are.
const MIGRATIONS: &str = "database/migrations";

/// What the inbox's notices are, which a live part may read.
const INBOX: (&str, &str) = ("InboxItem", "inbox_items");

/// What a trigger's migration is given.
#[derive(Debug, Serialize)]
struct Watch<'table> {
    /// The table it is on.
    table: &'table str,
    /// The entity, which its version is kept by.
    topic: &'table str,
}

/// The entities a live part may read, each with its table: the app's own, not a
/// module's, and the inbox's notices when the app keeps them.
///
/// # Errors
///
/// What [`entity::specs`] and [`part::kept`] return.
fn tables(root: &Path) -> Result<Vec<(String, String)>, Error> {
    let mut out: Vec<(String, String)> = entity::specs(root)?
        .into_iter()
        .filter(|(path, _)| module::of(path).is_none())
        .map(|(_, spec)| (spec.name, spec.table))
        .collect();
    if part::kept(root)? {
        out.push((INBOX.0.to_owned(), INBOX.1.to_owned()));
    }
    Ok(out)
}

/// The names of the entities a live part may read.
///
/// # Errors
///
/// What [`tables`] returns.
pub(crate) fn watched(root: &Path) -> Result<Vec<String>, Error> {
    Ok(tables(root)?.into_iter().map(|(name, _)| name).collect())
}

/// What is refused of `live`, the entities a part reads, when it may read those
/// `watched`: one line each.
pub(crate) fn unwatched(live: &[String], watched: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for (nth, name) in live.iter().enumerate() {
        if live.get(..nth).is_some_and(|before| before.contains(name)) {
            out.push(format!("`live` names `{name}` twice"));
        } else if !watched.contains(name) {
            out.push(format!(
                "`live` names `{name}`, which is no entity of the app's; a live part reads `{}`",
                watched.join("`, `")
            ));
        }
    }
    out
}

/// The entities the app's live parts read, each once, in order.
///
/// # Errors
///
/// What [`block::all`] and [`page::watched`] return.
fn read(root: &Path) -> Result<Vec<String>, Error> {
    let mut out: Vec<String> = block::all(root)?
        .iter()
        .flat_map(|(_, block)| block.live().to_vec())
        .collect();
    out.extend(page::watched(root)?);
    out.sort();
    out.dedup();
    Ok(out)
}

/// Whether the app has a live part.
///
/// # Errors
///
/// What [`read`] returns.
pub(crate) fn present(root: &Path) -> Result<bool, Error> {
    Ok(!read(root)?.is_empty())
}

/// What `regenerate` writes for the live parts: the stream, its core, the model,
/// the event's template and the wire, in an app that has one, or had.
///
/// # Errors
///
/// What [`outputs::rendered`] and [`engine::holds`] return.
pub(crate) fn current(root: &Path) -> Result<Vec<Planned>, Error> {
    let recipe = catalog::recipe("block")?;
    let mut planned = Vec::new();
    for output in &recipe.outputs {
        if !output.id.starts_with(OUTPUTS) || output.kind == Kind::Once {
            continue;
        }
        // They are written as they are: none has a value of the app's.
        planned.push(outputs::planned(&recipe, output)?);
    }
    if present(root)? {
        return Ok(planned);
    }
    let mut had = Vec::new();
    for one in planned {
        if engine::holds(root, &one)? {
            had.push(one);
        }
    }
    Ok(had)
}

/// The stems of the app's migrations.
fn stems(root: &Path) -> Result<Vec<String>, Error> {
    engine::stems(&root.join(MIGRATIONS), ".rs")
}

/// The migrations a live part needs and the app lacks: the versions' table,
/// then a trigger for each entity read whose table has none, each in its own
/// file, in order, the first at `at` and each after the app's `newest`.
///
/// # Errors
///
/// [`Error::Refused`] for a version that is not after the newest, and what
/// [`outputs::rendered`] returns.
pub(crate) fn migrations(
    root: &Path,
    at: Option<&str>,
    newest: &mut Option<String>,
) -> Result<Vec<Planned>, Error> {
    let lacking = lacking(root)?;
    let recipe = catalog::recipe("block")?;
    let mut out = Vec::new();
    for (nth, (id, table, topic)) in lacking.iter().enumerate() {
        let version = match newest.as_deref() {
            Some(last) if nth > 0 => rules::next_version(last),
            newest => rules::version(at, newest).map_err(Error::Refused)?,
        };
        let output = recipe.output(id)?;
        let names = [("version", version.as_str()), ("table", table.as_str())];
        out.push(outputs::rendered(
            &recipe,
            output,
            &names,
            &Watch { table, topic },
        )?);
        *newest = Some(version);
    }
    Ok(out)
}

/// What `regenerate --check` says of the migrations the live parts lack.
///
/// # Errors
///
/// What [`lacking`] returns.
pub(crate) fn missing(root: &Path) -> Result<Vec<String>, Error> {
    Ok(lacking(root)?
        .into_iter()
        .map(|(id, table, _)| match id {
            "live-migration" => {
                "missing the migration of `live_versions` (recipe `block`)".to_owned()
            }
            _ => format!("missing the migration that watches `{table}` (recipe `block`)"),
        })
        .collect())
}

/// The migrations the live parts lack, each its output, its table and its
/// entity.
///
/// # Errors
///
/// What [`read`], [`tables`] and [`stems`] return.
fn lacking(root: &Path) -> Result<Vec<(&'static str, String, String)>, Error> {
    let read = read(root)?;
    if read.is_empty() {
        return Ok(Vec::new());
    }
    let stems = stems(root)?;
    let has = |end: &str| stems.iter().any(|stem| stem.ends_with(end));
    let mut out = Vec::new();
    if !has("_create_live_versions_table") {
        out.push(("live-migration", "live_versions".to_owned(), String::new()));
    }
    let tables = tables(root)?;
    for name in read {
        let Some((_, table)) = tables.iter().find(|(entity, _)| *entity == name) else {
            continue;
        };
        if !has(&format!("_watch_{table}_live")) {
            out.push(("live-watch", table.clone(), name));
        }
    }
    Ok(out)
}

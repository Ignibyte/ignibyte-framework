//! The `entity` recipe: `ignibyte make:entity` writes a spec and everything
//! made from it, and `ignibyte regenerate` brings the generated files, and
//! the table by an alter migration, up to every spec.
//!
//! Nothing records what was run. The specs in `entities/` and their
//! snapshots in `entities/.schema/`, the app's and each module's, are the
//! whole state.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use crate::action;
use crate::block;
use crate::calculator;
use crate::catalog::{self, Kind, Recipe};
use crate::crud;
use crate::engine::{self, Mode, Planned};
use crate::entity::diff;
use crate::entity::diff::Drops;
use crate::entity::emit::{self, Tables};
use crate::entity::spec::{Arguments, Spec};
use crate::error::Error;
use crate::export;
use crate::feed;
use crate::framework;
use crate::guide;
use crate::icons;
use crate::inbox;
use crate::library;
use crate::live;
use crate::members;
use crate::module;
use crate::page;
use crate::part;
use crate::product;
use crate::render;
use crate::role;
use crate::rules;
use crate::seed;
use crate::shell;
use crate::specs;
use crate::workflow;
use crate::written;

/// The folder of the specs.
const SPECS: &str = "entities";

/// The folder of the app's migrations.
const MIGRATIONS: &str = "database/migrations";

/// A spec on disk, with the snapshot beside it.
struct Entity {
    /// The spec's path in the app.
    path: String,
    /// The spec.
    spec: Spec,
    /// The spec as its migrations made the table; none for a spec being made.
    snapshot: Option<Spec>,
}

/// `ignibyte make:entity`: a new spec and what it generates.
///
/// # Errors
///
/// [`Error::Specs`] for arguments that make no entity, [`Error::Refused`]
/// when the app has no such module, the entity exists, another spec waits
/// on `regenerate`, or `at` is no later version, and what
/// [`engine::apply`] returns.
pub(crate) fn make(
    root: &Path,
    arguments: &Arguments<'_>,
    within: Option<&str>,
    at: Option<&str>,
    mode: Mode,
) -> Result<Vec<String>, Error> {
    let recipe = catalog::recipe("entity")?;
    let spec = Spec::from_arguments(arguments).map_err(Error::Specs)?;
    let within = within.map(|name| module::named(root, name)).transpose()?;
    let path = module::place(
        within,
        &render::path(
            &recipe,
            &recipe.output("spec")?.path,
            &[("file", &spec.file())],
        )?,
    );
    if engine::read(&root.join(&path))?.is_some() {
        return Err(Error::Refused(format!(
            "`{path}` already exists; edit it, and `ignibyte regenerate` writes the change"
        )));
    }
    let mut entities = load(root)?;
    for entity in &entities {
        if pending(entity)?.is_some() {
            return Err(Error::Refused(format!(
                "{} differs from its snapshot; run `ignibyte regenerate` first, which writes \
                 its alter migration",
                entity.path
            )));
        }
    }
    entities.push(Entity {
        path: path.clone(),
        spec: spec.clone(),
        snapshot: None,
    });
    let taken = clashes(&entities);
    if !taken.is_empty() {
        return Err(Error::Specs(taken));
    }
    fresh(root, &recipe, &spec)?;
    entities.sort_by(|a, b| a.path.cmp(&b.path));
    let tables = tables(root, &entities)?;
    let version = rules::version(at, newest(root)?.as_deref()).map_err(Error::Refused)?;
    let create = recipe.output("create")?;
    let mut plan = vec![
        Planned {
            path: path.clone(),
            kind: Kind::Seam,
            recipe: recipe.id.clone(),
            text: spec.text(),
            region: None,
            anchor: None,
        },
        rust(
            &recipe,
            within,
            create,
            &[("version", &version), ("table", &spec.table)],
            &emit::create(&path, &spec, &tables),
        )?,
    ];
    plan.extend(generated(&recipe, &entities)?);
    plan.extend(modules(root, &entities)?);
    // A page may have a path the new entity's crud would want.
    page::clear(root, &listed(&entities))?;
    engine::apply(root, &icons::with(root, plan)?, mode)
}

/// Refuses an entity whose name or files the app has: its model is
/// generated, and would be written over the app's.
fn fresh(root: &Path, recipe: &Recipe, spec: &Spec) -> Result<(), Error> {
    let name = &spec.name;
    let mut taken = rules::is_prelude(name) || rules::is_field_type(name);
    for id in ["entity", "crud", "list", "members", "dashboard"] {
        taken = taken || catalog::recipe(id)?.names().any(|own| own == name);
    }
    if taken {
        return Err(Error::Specs(vec![format!(
            "`{name}` is a name the generated files use; give the entity another"
        )]));
    }
    let file = spec.file();
    let path = render::path(recipe, &recipe.output("model")?.path, &[("file", &file)])?;
    if engine::read(&root.join(&path))?.is_some() {
        return Err(Error::Refused(format!(
            "`{path}` exists, which `make:entity {name}` would write over; choose another name"
        )));
    }
    Ok(())
}

/// `ignibyte regenerate`: an alter migration for each spec that differs from
/// its snapshot, and every generated file. In [`Mode::Check`] it writes
/// nothing and fails on anything it would write.
///
/// # Errors
///
/// [`Error::Specs`] for a spec that is refused or a difference an alter
/// refuses, [`Error::Refused`] when `at` is no later version,
/// [`Error::Drift`] from a check, and what [`engine::apply`] returns.
pub(crate) fn regenerate(
    root: &Path,
    drops: Drops,
    at: Option<&str>,
    mode: Mode,
) -> Result<Vec<String>, Error> {
    let recipe = catalog::recipe("entity")?;
    let entities = load(root)?;
    let tables = tables(root, &entities)?;
    let mut problems = Vec::new();
    let mut altered = Vec::new();
    for entity in &entities {
        let Some(old) = pending(entity)? else {
            continue;
        };
        match diff::changes(&entity.path, old, &entity.spec, drops) {
            Ok(changes) => altered.push((entity, old, changes)),
            Err(lines) => problems.extend(lines),
        }
    }
    if mode == Mode::Check {
        return check(root, &recipe, &entities);
    }
    if !problems.is_empty() {
        return Err(Error::Specs(problems));
    }
    // Asked before anything goes, for a manifest that cannot be moved is refused.
    let moved = framework::moved(root)?;
    let mut plan = Vec::new();
    let mut newest = newest(root)?;
    let output = recipe.output("alter")?;
    let steps = altered.iter().filter(|(_, _, changes)| !changes.is_empty());
    let mut left = at;
    for (nth, (entity, old, changes)) in steps.enumerate() {
        // `--at` names the first alter's version; each further one is a
        // second later, so they keep their order.
        let given = if nth == 0 { at } else { None };
        left = None;
        let version = rules::version(given, newest.as_deref()).map_err(Error::Refused)?;
        plan.push(rust(
            &recipe,
            module::of(&entity.path),
            output,
            &[("version", &version), ("table", &entity.spec.table)],
            &emit::alter(&entity.path, &entity.spec, old, changes, &tables),
        )?);
        newest = Some(version);
    }
    let live = live::migrations(root, left, &mut newest)?;
    if !live.is_empty() {
        left = None;
    }
    plan.extend(live);
    if page::has_members(root)? {
        let members = members::migration(root, left, &mut newest)?;
        if !members.is_empty() {
            left = None;
        }
        plan.extend(members);
    }
    let inbox = inbox::migrations(root, left, &mut newest)?;
    if !inbox.is_empty() {
        left = None;
    }
    plan.extend(inbox);
    let queued = part::queued(root, left, &mut newest)?;
    if !queued.is_empty() {
        left = None;
    }
    plan.extend(queued);
    plan.extend(crud::later(root, &listed(&entities), left, &mut newest)?);
    let mut kept = everything(root, &recipe, &entities)?;
    let mut gone = Vec::new();
    if mode == Mode::Write {
        let orphans = orphans(root, &entities, &kept)?;
        if !orphans.is_empty() {
            // What a write would refuse is refused while every file is still there.
            let all: Vec<Planned> = plan.iter().chain(&kept).cloned().collect();
            engine::apply(root, &all, Mode::DryRun)?;
            gone = deleted(root, &orphans)?;
            // Planned again, for some of it was read from what has gone: the icons a
            // deleted page's template named.
            kept = everything(root, &recipe, &entities)?;
        }
    }
    plan.extend(kept);
    let mut lines = engine::apply(root, &plan, mode)?;
    if mode == Mode::Write {
        lines.extend(gone);
        lines.extend(moved);
        lines.push(format!("ignibyte regenerate: {}", current(entities.len())));
    }
    Ok(lines)
}

/// Each generated file of the app at `root` that no recipe writes now, as when its
/// spec was deleted. `kept` is what the recipes keep current for `entities`.
fn orphans(root: &Path, entities: &[Entity], kept: &[Planned]) -> Result<Vec<String>, Error> {
    let specs = entities.iter().map(|entity| entity.path.clone());
    let written: BTreeSet<String> = kept
        .iter()
        .map(|one| one.path.clone())
        .chain(specs)
        .collect();
    written::orphans(root, &written)
}

/// Deletes `orphans`, and says so, a line each.
fn deleted(root: &Path, orphans: &[String]) -> Result<Vec<String>, Error> {
    let mut lines = Vec::new();
    for path in orphans {
        fs::remove_file(root.join(path)).map_err(Error::io(format!("delete {path}")))?;
        lines.push(format!("deleted {path}: no recipe writes it now"));
    }
    Ok(lines)
}

/// `entities` as the other recipes read them.
fn listed(entities: &[Entity]) -> Vec<crud::Listed<'_>> {
    entities
        .iter()
        .map(|entity| (entity.path.as_str(), &entity.spec))
        .collect()
}

/// The check: every spec that waits on an alter, then every generated file
/// that differs.
fn check(root: &Path, recipe: &Recipe, entities: &[Entity]) -> Result<Vec<String>, Error> {
    let mut lines: Vec<String> = entities
        .iter()
        .filter(|entity| {
            entity
                .snapshot
                .as_ref()
                .is_some_and(|old| *old != entity.spec)
        })
        .map(|entity| {
            format!(
                "changed {}: differs from its snapshot; `ignibyte regenerate` writes the change",
                entity.path
            )
        })
        .collect();
    lines.extend(live::missing(root)?);
    if page::has_members(root)? {
        lines.extend(members::missing(root)?);
    }
    lines.extend(inbox::missing(root)?);
    lines.extend(part::missing(root)?);
    lines.extend(crud::missing(root, &listed(entities))?);
    let plan = everything(root, recipe, entities)?;
    lines.extend(orphans(root, entities, &plan)?.into_iter().map(|path| {
        format!("behind {path}: no recipe writes it now; `ignibyte regenerate` deletes it")
    }));
    match engine::apply(root, &plan, Mode::Check) {
        Ok(_) => {}
        Err(Error::Drift(stale)) => lines.extend(stale),
        Err(error) => return Err(error),
    }
    if lines.is_empty() {
        Ok(vec![format!(
            "ignibyte regenerate --check: {}",
            current(entities.len())
        )])
    } else {
        Err(Error::Drift(lines))
    }
}

/// Everything the recipes keep current in the app at `root`: each spec's
/// generated files, then every other recipe's.
fn everything(root: &Path, recipe: &Recipe, entities: &[Entity]) -> Result<Vec<Planned>, Error> {
    let mut plan = framework::current(root)?;
    plan.extend(generated(recipe, entities)?);
    plan.extend(emptied(root, recipe, entities)?);
    plan.extend(role::current(root)?);
    plan.extend(shell::current(root)?);
    let listed = listed(entities);
    let cruds = crud::current(root, &listed)?;
    plan.extend(page::beside(root, &listed, &cruds)?);
    plan.extend(cruds.plan);
    plan.extend(library::current(root)?);
    plan.extend(part::current(root)?);
    plan.extend(block::current(root)?);
    plan.extend(live::current(root)?);
    plan.extend(action::current(root)?);
    plan.extend(feed::current(root)?);
    plan.extend(export::current(root)?);
    plan.extend(calculator::current(root)?);
    plan.extend(seed::current(root)?);
    plan.extend(guide::current(root)?);
    plan.extend(product::current(root)?);
    plan.extend(specs::current(root)?);
    plan.extend(workflow::current(root)?);
    plan.extend(modules(root, entities)?);
    icons::with(root, plan)
}

/// What the `module` recipe keeps current, given what `entities` its
/// modules hold.
fn modules(root: &Path, entities: &[Entity]) -> Result<Vec<Planned>, Error> {
    let paths: Vec<&str> = entities.iter().map(|entity| entity.path.as_str()).collect();
    let listed = listed(entities);
    let cruds: Vec<&str> = crud::with(root, &listed)?
        .into_iter()
        .map(|(path, _)| path)
        .collect();
    module::current(root, &paths, &cruds)
}

/// What the recipes write into the app at `root` as it stands: each spec as
/// the seam it is, then [`everything`]. No alter migration is planned.
///
/// # Errors
///
/// What [`load`] and the recipes' plans return.
pub(crate) fn planned(root: &Path) -> Result<Vec<Planned>, Error> {
    let recipe = catalog::recipe("entity")?;
    let entities = load(root)?;
    let spec = recipe.output("spec")?;
    let mut plan: Vec<Planned> = entities
        .iter()
        .map(|entity| Planned {
            path: entity.path.clone(),
            kind: spec.kind,
            recipe: recipe.id.clone(),
            text: String::new(),
            region: None,
            anchor: None,
        })
        .collect();
    plan.extend(everything(root, &recipe, &entities)?);
    Ok(plan)
}

/// The line saying `count` entities need nothing written.
fn current(count: usize) -> String {
    match count {
        0 => "the app has no entity".to_owned(),
        1 => "1 entity is current".to_owned(),
        count => format!("{count} entities are current"),
    }
}

/// Every spec in the app with its path, in path order.
///
/// # Errors
///
/// What [`load`] returns.
pub(crate) fn specs(root: &Path) -> Result<Vec<(String, Spec)>, Error> {
    Ok(load(root)?
        .into_iter()
        .map(|entity| (entity.path, entity.spec))
        .collect())
}

/// The snapshot `entity`'s spec differs from; none when it matches.
///
/// # Errors
///
/// [`Error::Specs`] for a spec with no snapshot: it was written by hand.
fn pending(entity: &Entity) -> Result<Option<&Spec>, Error> {
    match &entity.snapshot {
        Some(old) if *old == entity.spec => Ok(None),
        Some(old) => Ok(Some(old)),
        None => Err(Error::Specs(vec![format!(
            "{}: it has no snapshot in `{SPECS}/.schema/`; `ignibyte make:entity` writes a \
             spec with its snapshot and its create migration, and a spec written by hand \
             has neither",
            entity.path
        )])),
    }
}

/// Why the last of two of `entities` cannot be, one line each: they share
/// a name or a table. The app and its modules have one database and
/// one set of paths between them.
fn clashes(entities: &[Entity]) -> Vec<String> {
    let mut problems = Vec::new();
    for (nth, entity) in entities.iter().enumerate() {
        let earlier = || entities.iter().take(nth);
        if let Some(other) = earlier().find(|other| other.spec.table == entity.spec.table) {
            problems.push(format!(
                "{}: `table` is `{}`, which is {}'s",
                entity.path, entity.spec.table, other.path
            ));
        } else if let Some(other) = earlier().find(|other| other.spec.name == entity.spec.name) {
            problems.push(format!(
                "{}: `name` is `{}`, which is {}'s",
                entity.path, entity.spec.name, other.path
            ));
        }
    }
    problems
}

/// Every spec in the app and its modules with its snapshot, in path order.
///
/// # Errors
///
/// [`Error::Specs`] naming every spec or snapshot that is refused, a spec
/// whose file is not its name, and two specs with one name or table.
fn load(root: &Path) -> Result<Vec<Entity>, Error> {
    let mut out: Vec<Entity> = Vec::new();
    let mut problems = Vec::new();
    let mut found = Vec::new();
    for folder in folders(root, SPECS)? {
        for stem in engine::stems(&root.join(&folder), ".entity.toml")? {
            found.push((folder.clone(), stem));
        }
    }
    for (folder, stem) in found {
        let path = format!("{folder}/{stem}.entity.toml");
        let text = engine::read(&root.join(&path))?.unwrap_or_default();
        let spec = match Spec::parse(&path, &text) {
            Ok(spec) => spec,
            Err(lines) => {
                problems.extend(lines);
                continue;
            }
        };
        if spec.file() != stem {
            problems.push(format!(
                "{path}: `name` is `{}`, whose spec is `{folder}/{}.entity.toml`",
                spec.name,
                spec.file()
            ));
        }
        let at = format!("{folder}/.schema/{stem}.toml");
        let snapshot = match engine::read(&root.join(&at))? {
            None => None,
            Some(text) => match Spec::parse(&at, &text) {
                Ok(snapshot) => Some(snapshot),
                Err(lines) => {
                    problems.extend(lines);
                    None
                }
            },
        };
        out.push(Entity {
            path,
            spec,
            snapshot,
        });
    }
    problems.extend(clashes(&out));
    if problems.is_empty() {
        Ok(out)
    } else {
        Err(Error::Specs(problems))
    }
}

/// The folder `folder` of the app and of each of its modules.
fn folders(root: &Path, folder: &str) -> Result<Vec<String>, Error> {
    let mut out = vec![folder.to_owned()];
    let names = module::names(root)?;
    out.extend(names.iter().map(|name| module::place(Some(name), folder)));
    Ok(out)
}

/// Why `entity`'s field `name` may not reference `to`, when that crosses a
/// module's boundary; none when it may. A module touches only its own
/// tables, but for the user its owner is, whom its table names and its
/// code knows by id.
fn crossing(entity: &Entity, name: &str, to: &str, entities: &[Entity]) -> Option<String> {
    let within = module::of(&entity.path);
    let theirs = match entities.iter().find(|other| other.spec.name == to) {
        Some(other) => module::of(&other.path),
        None if entity.spec.owner.as_deref() == Some(name) => return None,
        None => None,
    };
    let side = |module: Option<&str>| match module {
        Some(module) => format!("the module `{module}`'s"),
        None => "the app's".to_owned(),
    };
    (within != theirs).then(|| {
        format!(
            "{}: field `{name}` references `{to}`, which is {}, and the entity is {}; a \
             module touches only its own tables (its `owner` alone may be the app's user)",
            entity.path,
            side(theirs),
            side(within)
        )
    })
}

/// The table of each model `entities` reference: an entity's own, or for a
/// model the app wrote in `src/models/`, the one its `#[model]` names, or
/// the plural of its name.
///
/// # Errors
///
/// [`Error::Specs`] for a reference to a model that is neither, and for an
/// enum whose name is an entity's or another enum's.
fn tables(root: &Path, entities: &[Entity]) -> Result<Tables, Error> {
    let mut out: Tables = entities
        .iter()
        .map(|entity| (entity.spec.name.clone(), entity.spec.table.clone()))
        .collect();
    let mut problems = Vec::new();
    let mut enums: BTreeMap<String, &str> = BTreeMap::new();
    for entity in entities {
        for (name, field) in &entity.spec.fields {
            let enumeration = emit::enum_name(&entity.spec, name);
            let held = field.values.as_ref().and_then(|_| {
                let named = entities.iter().find(|other| other.spec.name == enumeration);
                named
                    .map(|_| "an entity's name".to_owned())
                    .or_else(|| enums.get(&enumeration).map(|path| format!("{path}'s too")))
            });
            if let Some(held) = held {
                problems.push(format!(
                    "{}: field `{name}` makes the enum `{enumeration}`, which is {held}",
                    entity.path
                ));
            } else if field.values.is_some() {
                enums.insert(enumeration, &entity.path);
            }
            let Some(to) = &field.to else { continue };
            if let Some(problem) = crossing(entity, name, to, entities) {
                problems.push(problem);
                continue;
            }
            if out.contains_key(to) {
                continue;
            }
            let file = rules::snake(to);
            if let Some(text) = engine::read(&root.join(format!("src/models/{file}.rs")))? {
                let table = table(&text).map_or_else(|| rules::plural(&file), str::to_owned);
                out.insert(to.clone(), table);
            } else {
                problems.push(format!(
                    "{}: field `{name}` references `{to}`, which is neither an entity nor a \
                     model in `src/models/{file}.rs`",
                    entity.path
                ));
            }
        }
    }
    if problems.is_empty() {
        Ok(out)
    } else {
        Err(Error::Specs(problems))
    }
}

/// The table the `#[model(…)]` of the Rust file `text` names; none when it
/// names none.
fn table(text: &str) -> Option<&str> {
    let (_, after) = text.split_once("#[model(")?;
    let (arguments, _) = after.split_once(")]")?;
    let (_, value) = arguments.split_once("table")?;
    let value = value.trim_start().strip_prefix('=')?.trim_start();
    value.strip_prefix('"')?.split('"').next()
}

/// The version of a migration the app's next is, or `at` when it is given.
///
/// # Errors
///
/// [`Error::Refused`] when `at` is no version later than every migration's,
/// and [`Error::Io`] when a folder of them cannot be read.
pub(crate) fn version(root: &Path, at: Option<&str>) -> Result<String, Error> {
    rules::version(at, newest(root)?.as_deref()).map_err(Error::Refused)
}

/// The stem of the newest migration of the app and its modules, which run
/// in one order.
///
/// # Errors
///
/// [`Error::Io`] when a folder of them cannot be listed.
pub(crate) fn newest(root: &Path) -> Result<Option<String>, Error> {
    let mut newest = None;
    for folder in folders(root, MIGRATIONS)? {
        newest = newest.max(engine::stems(&root.join(folder), ".rs")?.pop());
    }
    Ok(newest)
}

/// The path of each migration of the app at `root` and of its modules.
///
/// # Errors
///
/// [`Error::Io`] when a folder of them cannot be listed.
pub(crate) fn migrations(root: &Path) -> Result<Vec<String>, Error> {
    let mut out = Vec::new();
    for folder in folders(root, MIGRATIONS)? {
        let stems = engine::stems(&root.join(&folder), ".rs")?;
        out.extend(stems.iter().map(|stem| format!("{folder}/{stem}.rs")));
    }
    Ok(out)
}

/// The empty declaration of models for the app, and for each module, whose
/// last entity is gone.
fn emptied(root: &Path, recipe: &Recipe, entities: &[Entity]) -> Result<Vec<Planned>, Error> {
    let mut plan = Vec::new();
    let modules = module::names(root)?;
    let named = modules.iter().map(|name| Some(name.as_str()));
    let each = std::iter::once(None).chain(named);
    for within in each {
        if !entities
            .iter()
            .any(|entity| module::of(&entity.path) == within)
        {
            let empty = declared(recipe, within, &[])?;
            for planned in empty {
                if engine::holds(root, &planned)? {
                    plan.push(planned);
                }
            }
        }
    }
    Ok(plan)
}

/// The files every spec generates: its snapshot and its model, and the
/// models' declarations of the app and of each module. `entities` are in path order, so each side's are together.
fn generated(recipe: &Recipe, entities: &[Entity]) -> Result<Vec<Planned>, Error> {
    let mut plan = Vec::new();
    let sides = entities.chunk_by(|left, right| module::of(&left.path) == module::of(&right.path));
    for side in sides {
        let within = side.first().and_then(|entity| module::of(&entity.path));
        plan.extend(declared(recipe, within, side)?);
    }
    Ok(plan)
}

/// [`generated`], for the `entities` of the app or of the module `within`.
fn declared(
    recipe: &Recipe,
    within: Option<&str>,
    entities: &[Entity],
) -> Result<Vec<Planned>, Error> {
    let mut plan = Vec::new();
    let mut modules = String::new();
    let mut exports = String::new();
    for entity in entities {
        let spec = &entity.spec;
        let file = spec.file();
        let names = [("file", file.as_str())];
        let snapshot = recipe.output("snapshot")?;
        plan.push(Planned {
            path: module::place(within, &render::path(recipe, &snapshot.path, &names)?),
            kind: snapshot.kind,
            recipe: recipe.id.clone(),
            text: format!(
                "# @generated by `ignibyte make:entity` (recipe `{}`) from `{}`.\n# The spec \
                 as its migrations made the table. Never edit this file: `ignibyte \
                 regenerate` rewrites it with each alter migration.\n\n{}",
                recipe.id,
                entity.path,
                spec.text()
            ),
            region: None,
            anchor: None,
        });
        // A module's table names its owner, and its model has no relation
        // to a model the module cannot see.
        let seen =
            |to: &str| within.is_none() || entities.iter().any(|other| other.spec.name == to);
        plan.push(rust(
            recipe,
            within,
            recipe.output("model")?,
            &names,
            &emit::model(&entity.path, spec, seen),
        )?);
        let mut names: Vec<String> = spec
            .fields
            .iter()
            .filter(|(_, field)| field.values.is_some())
            .map(|(name, _)| emit::enum_name(spec, name))
            .collect();
        names.push(spec.name.clone());
        names.sort();
        modules.push_str(&format!("mod {file};\n"));
        exports.push_str(&match names.as_slice() {
            [name] => format!("pub use {file}::{name};\n"),
            names => format!("pub use {file}::{{{}}};\n", names.join(", ")),
        });
    }
    let models = recipe.output("models")?;
    let path = module::place(within, &models.path);
    let text = match entities {
        [] => String::new(),
        _ => render::rustfmt(&path, &format!("{modules}\n{exports}"))?,
    };
    plan.push(Planned {
        path,
        kind: models.kind,
        recipe: recipe.id.clone(),
        text,
        region: Some("models".to_owned()),
        anchor: None,
    });
    Ok(plan)
}

/// A Rust file of the app, or of the module `within`, planned from
/// `output`'s template and `context`, formatted.
fn rust(
    recipe: &Recipe,
    within: Option<&str>,
    output: &catalog::Output,
    names: &[(&str, &str)],
    context: &impl serde::Serialize,
) -> Result<Planned, Error> {
    let path = module::place(within, &render::path(recipe, &output.path, names)?);
    let source = render::template(
        recipe,
        output.template.as_deref().unwrap_or_default(),
        context,
    )?;
    Ok(Planned {
        text: render::rustfmt(&path, &source)?,
        path,
        kind: output.kind,
        recipe: recipe.id.clone(),
        region: None,
        anchor: None,
    })
}

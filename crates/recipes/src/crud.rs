//! The `crud` recipe: `ignibyte make:crud` writes an entity's list, show,
//! create, edit and delete in two halves. The handlers and the pages are
//! seams, written once. The inputs, the queries, the props and the field
//! list are generated from the entity's spec, and `ignibyte regenerate`
//! keeps them current.
//!
//! Nothing records that the command ran: an entity has a crud when its
//! generated Rust file exists.

use std::path::Path;

use serde::Serialize;

use crate::catalog::{self, Output, Recipe};
use crate::engine::{self, Mode, Planned};
use crate::entity::{self, Field, Spec, Type};
use crate::error::Error;
use crate::module;
use crate::render;
use crate::shell;

/// The output whose file says an entity has a crud.
const MARK: &str = "queries";

/// The name the edit form posts the row's version under, which no field
/// may have.
const VERSION: &str = "version";

/// The model a crud's owner is.
const USER: &str = "User";

/// A `string`'s longest length when its spec gives none: the column's.
const STRING_MAX: u32 = 255;

/// The largest whole number a page's JavaScript holds exactly, 2^53 - 1. A
/// row reaches the page as JSON, so a `bigint` past it would come back
/// from an edit form rounded.
const SAFE_INTEGER: i64 = 9_007_199_254_740_991;

/// The most digits of a `decimal` whose bound an `f64` still tells from
/// the next value up.
const EXACT_DIGITS: u32 = 15;

/// The widest line the app's formatter leaves alone (`vite.config.ts`,
/// `fmt.printWidth`).
const TS_WIDTH: usize = 120;

/// An entity as the recipe reads it: its spec's path, and the spec.
pub(crate) type Listed<'specs> = (&'specs str, &'specs Spec);

/// What an entity's templates are given.
#[derive(Debug, Serialize)]
struct Crud {
    /// The spec's path, for the header.
    spec: String,
    /// The model's name: `Note`.
    name: String,
    /// The spec's file stem, and the generated module's name: `note`.
    file: String,
    /// The table, which is also the path and the pages' folder: `notes`.
    table: String,
    /// The list's title: `Notes`.
    list: String,
    /// One row's title: `Note`.
    one: String,
    /// One row, inside a sentence: `note`.
    lower: String,
    /// The rows, inside a sentence: `notes`.
    lower_list: String,
    /// The owner's relationship: `owner`.
    relation: String,
    /// The owner's column: `owner_id`.
    owner: String,
    /// Whether the entity is a module's, whose code knows a user by id.
    module: bool,
    /// The `use` lines of other crates.
    uses: Vec<String>,
    /// The models the Rust file names, as a `use` list.
    models: String,
    /// The condition a search adds to the list; none when no field is text.
    searched: Option<String>,
    /// The fields a form posts, in the spec's order.
    fields: Vec<Input>,
}

/// One field of a crud.
#[derive(Debug, Serialize)]
struct Input {
    /// The column, which is the form's key and the row's.
    name: String,
    /// The label.
    label: String,
    /// The spec's type.
    ty: &'static str,
    /// Whether a form must give a value.
    required: bool,
    /// Whether the list shows it.
    list: bool,
    /// Further lines of the TypeScript field: `max`, `values`.
    extra: Vec<String>,
    /// The type of the input struct's field.
    rust: String,
    /// The attributes above it.
    attributes: Vec<String>,
}

/// What the module's template is given.
#[derive(Debug, Serialize)]
struct Module<'cruds> {
    /// Each entity that has a crud.
    cruds: &'cruds [Crud],
    /// The handler modules, as a `use` list.
    handlers: String,
}

/// `ignibyte make:crud`: the crud of the entity named `name`.
///
/// # Errors
///
/// [`Error::Refused`] when the app has no shell, has no such entity, or the
/// entity has a crud; [`Error::Specs`] when the entity cannot have one;
/// and what [`engine::apply`] returns.
pub(crate) fn make(root: &Path, name: &str, mode: Mode) -> Result<Vec<String>, Error> {
    let recipe = catalog::recipe("crud")?;
    if !shell::present(root)? {
        return Err(Error::Refused(
            "the app has no shell, which a crud's pages stand in; run `ignibyte make:shell` first"
                .to_owned(),
        ));
    }
    let specs = entity::specs(root)?;
    let Some((path, spec)) = specs.iter().find(|(_, spec)| spec.name == name) else {
        return Err(Error::Refused(format!(
            "the app has no entity `{name}`; `ignibyte make:entity {name} …` makes one"
        )));
    };
    let mark = mark(&recipe, path, spec)?;
    if engine::read(&root.join(&mark))?.is_some() {
        return Err(Error::Refused(format!(
            "`{mark}` exists, so `{name}` has a crud; `ignibyte regenerate` brings it up to date"
        )));
    }
    let listed: Vec<Listed<'_>> = specs
        .iter()
        .map(|(path, spec)| (path.as_str(), spec))
        .collect();
    let mut with = self::with(root, &listed)?;
    with.push((path.as_str(), spec));
    with.sort_by_key(|(path, _)| *path);
    let entities: Vec<&str> = listed.iter().map(|(path, _)| *path).collect();
    let cruds: Vec<&str> = with.iter().map(|(path, _)| *path).collect();
    let mut plan = plan(&recipe, &with)?;
    plan.extend(module::current(root, &entities, &cruds)?);
    engine::apply(root, &plan, mode)
}

/// Those of `entities` that have a crud.
///
/// # Errors
///
/// [`Error::Io`] when a file cannot be read.
pub(crate) fn with<'specs>(
    root: &Path,
    entities: &[Listed<'specs>],
) -> Result<Vec<Listed<'specs>>, Error> {
    let recipe = catalog::recipe("crud")?;
    let mut with = Vec::new();
    for (path, spec) in entities {
        if engine::read(&root.join(mark(&recipe, path, spec)?))?.is_some() {
            with.push((*path, *spec));
        }
    }
    Ok(with)
}

/// What `regenerate` writes for the cruds: the whole plan of every entity
/// that has one, and nothing when none has.
///
/// # Errors
///
/// [`Error::Specs`] when an entity that has a crud can no longer have one.
pub(crate) fn current(root: &Path, entities: &[Listed<'_>]) -> Result<Vec<Planned>, Error> {
    plan(&catalog::recipe("crud")?, &with(root, entities)?)
}

/// The path of the file that says the `spec` at `path` has a crud.
fn mark(recipe: &Recipe, path: &str, spec: &Spec) -> Result<String, Error> {
    let file = render::path(
        recipe,
        &recipe.output(MARK)?.path,
        &[("file", &spec.file())],
    )?;
    Ok(module::place(module::of(path), &file))
}

/// Why the entity at `path` cannot have a crud, one line each; none when it
/// can.
fn problems(path: &str, spec: &Spec) -> Vec<String> {
    let mut out = Vec::new();
    let owner = spec.owner.as_deref();
    match owner.and_then(|name| spec.field(name)) {
        None => out.push(format!(
            "{path}: it has no `owner`, and a crud is each user's own rows; name the field \
             that references `{USER}` as `owner`"
        )),
        Some(field) if field.to.as_deref() != Some(USER) => out.push(format!(
            "{path}: its owner references `{}`; a crud's owner is a `{USER}`",
            field.to.as_deref().unwrap_or_default()
        )),
        Some(_) => {}
    }
    for (name, field) in &spec.fields {
        if name == VERSION {
            out.push(format!(
                "{path}: field `{VERSION}` has the name the edit form posts the row's version under"
            ));
        }
        let reason = match field.ty {
            Type::Datetime => "a form needs the user's time zone to read one",
            Type::Json => "a form has no control for one",
            Type::Reference if Some(name.as_str()) != owner => {
                "a form needs the rows the user may choose from"
            }
            Type::String
            | Type::Text
            | Type::Int
            | Type::Bigint
            | Type::Decimal
            | Type::Bool
            | Type::Date
            | Type::Enum
            | Type::Reference => continue,
        };
        out.push(format!(
            "{path}: field `{name}` is a `{}`, which a crud cannot take yet: {reason}",
            field.ty.name()
        ));
    }
    out
}

/// Everything the recipe writes for the entities `with`, in path order,
/// which each have a crud or are being given one.
///
/// # Errors
///
/// [`Error::Specs`] naming each entity that cannot have a crud.
fn plan(recipe: &Recipe, with: &[Listed<'_>]) -> Result<Vec<Planned>, Error> {
    let refused: Vec<String> = with
        .iter()
        .flat_map(|(path, spec)| problems(path, spec))
        .collect();
    if !refused.is_empty() {
        return Err(Error::Specs(refused));
    }
    let mut out = Vec::new();
    for side in with.chunk_by(|(left, _), (right, _)| module::of(left) == module::of(right)) {
        out.extend(half(recipe, side)?);
    }
    Ok(out)
}

/// [`plan`], for the entities `with` of the app or of one module. A
/// module's provider calls its cruds' routes and the app's `modules` prop
/// lists them, so the wires are the app's alone.
fn half(recipe: &Recipe, with: &[Listed<'_>]) -> Result<Vec<Planned>, Error> {
    let within = with.first().and_then(|(path, _)| module::of(path));
    let cruds: Vec<Crud> = with.iter().map(|(path, spec)| crud(path, spec)).collect();
    let mut out = Vec::new();
    let mut modules = String::new();
    for crud in &cruds {
        let names = [("file", crud.file.as_str()), ("table", crud.table.as_str())];
        for id in [
            MARK,
            "fields",
            "handlers",
            "index-page",
            "show-page",
            "create-page",
            "edit-page",
        ] {
            out.push(rendered(recipe, recipe.output(id)?, &names, crud)?);
        }
        modules.push_str(&format!("pub mod {};\n", crud.table));
    }
    out.push(shell::planned(recipe, recipe.output("core")?)?);
    let handlers: Vec<&str> = cruds.iter().map(|crud| crud.table.as_str()).collect();
    out.push(rendered(
        recipe,
        recipe.output("module")?,
        &[],
        &Module {
            cruds: &cruds,
            handlers: handlers.join(", "),
        },
    )?);
    let region = recipe.output("handlers-module")?;
    out.push(Planned {
        path: region.path.clone(),
        kind: region.kind,
        recipe: recipe.id.clone(),
        text: modules,
        region: region.region.clone(),
        anchor: None,
    });
    for planned in &mut out {
        planned.path = module::place(within, &planned.path);
    }
    if within.is_none() {
        for id in ["module-wire", "routes-wire", "nav-wire"] {
            out.push(shell::planned(recipe, recipe.output(id)?)?);
        }
    }
    Ok(out)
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

/// What the templates are given for the entity at `path`.
fn crud(path: &str, spec: &Spec) -> Crud {
    let relation = spec.owner.clone().unwrap_or_default();
    let mut uses = vec![
        "use laravel::model::{create, update};".to_owned(),
        "use laravel::pagination::Paginator;".to_owned(),
        "use serde::Serialize;".to_owned(),
    ];
    let within = module::of(path).is_some();
    let mut models = vec![spec.name.clone()];
    if !within {
        models.push(USER.to_owned());
    }
    let mut fields = Vec::new();
    let mut searched = Vec::new();
    let posted = spec.fields.iter().filter(|(name, _)| *name != relation);
    for (name, field) in posted {
        match field.ty {
            Type::Decimal => uses.push("use laravel::numeric::Decimal;".to_owned()),
            Type::Date => uses.push("use laravel::time::civil::Date;".to_owned()),
            Type::Enum => models.push(entity::enum_name(spec, name)),
            Type::String | Type::Text => {
                searched.push(format!("{}::{name}.contains(&term)", spec.name));
            }
            Type::Int
            | Type::Bigint
            | Type::Bool
            | Type::Datetime
            | Type::Reference
            | Type::Json => {}
        }
        fields.push(input(spec, name, field));
    }
    // A list needs a column: an entity whose fields are all long text shows
    // its first.
    let listed = fields.iter().any(|field| field.list);
    if let Some(first) = fields.first_mut().filter(|_| !listed) {
        first.list = true;
    }
    uses.sort();
    uses.dedup();
    models.sort();
    let file = spec.file();
    let lower = file.replace('_', " ");
    let lower_list = spec.table.replace('_', " ");
    Crud {
        spec: path.to_owned(),
        name: spec.name.clone(),
        list: capitalized(&lower_list),
        one: capitalized(&lower),
        lower,
        lower_list,
        owner: format!("{relation}_id"),
        relation,
        uses,
        module: within,
        models: match models.as_slice() {
            [model] => model.clone(),
            models => format!("{{{}}}", models.join(", ")),
        },
        searched: (!searched.is_empty()).then(|| searched.join(" | ")),
        fields,
        table: spec.table.clone(),
        file,
    }
}

/// `text` with its first letter a capital: `purchase orders` is `Purchase
/// orders`.
fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|first| first.to_ascii_uppercase().to_string() + chars.as_str())
        .unwrap_or_default()
}

/// The field `name` of `spec` as a form posts it and a page shows it.
fn input(spec: &Spec, name: &str, field: &Field) -> Input {
    // A checkbox always answers: ticked, or left out and so false.
    let answered = field.ty == Type::Bool;
    let required = !field.optional && !answered;
    let mut rules: Vec<String> = Vec::new();
    if required {
        rules.push("required".to_owned());
    }
    let mut extra = Vec::new();
    let base = match field.ty {
        Type::String => {
            let max = field.max.unwrap_or(STRING_MAX);
            rules.push(format!("max_length({max})"));
            extra.push(format!("max: {max},"));
            "String".to_owned()
        }
        Type::Text => "String".to_owned(),
        Type::Int => "i32".to_owned(),
        Type::Bigint => {
            rules.push(format!("between(-{SAFE_INTEGER}, {SAFE_INTEGER})"));
            "i64".to_owned()
        }
        Type::Bool => "bool".to_owned(),
        Type::Decimal => {
            let (precision, scale) = (
                field.precision.unwrap_or_default(),
                field.scale.unwrap_or_default(),
            );
            rules.push(format!("decimal(0, {scale})"));
            rules
                .extend(bound(precision, scale).map(|bound| format!("between(-{bound}, {bound})")));
            "Decimal".to_owned()
        }
        Type::Date => {
            rules.push("date".to_owned());
            "Date".to_owned()
        }
        Type::Enum => {
            extra.extend(values(field.values.as_deref().unwrap_or_default()));
            entity::enum_name(spec, name)
        }
        // `problems` refuses these before a plan is made.
        Type::Datetime | Type::Reference | Type::Json => "String".to_owned(),
    };
    let mut attributes = Vec::new();
    if answered {
        attributes.push("#[serde(default)]".to_owned());
    }
    if !rules.is_empty() {
        attributes.push(format!("#[validate({})]", rules.join(", ")));
    }
    Input {
        name: name.to_owned(),
        label: capitalized(&name.replace('_', " ")),
        ty: field.ty.name(),
        required,
        list: !matches!(field.ty, Type::Text | Type::Json),
        extra: {
            extra.extend(default(field));
            extra
        },
        rust: if field.optional && !answered {
            format!("Option<{base}>")
        } else {
            base
        },
        attributes,
    }
}

/// The largest value a `decimal` column of `precision` digits, `scale` of
/// them after the point, holds: `999999.99` for 8 and 2. The column refuses
/// a larger one, and the form's rule says so before the database does. None
/// past [`EXACT_DIGITS`], where the rule could not tell the bound from the
/// next value.
fn bound(precision: u32, scale: u32) -> Option<String> {
    if !(1..=EXACT_DIGITS).contains(&precision) || scale > precision {
        return None;
    }
    let whole = "9".repeat(usize::try_from(precision - scale).ok()?);
    let fraction = "9".repeat(usize::try_from(scale).ok()?);
    Some(match (whole.is_empty(), fraction.is_empty()) {
        (_, true) => format!("{whole}.0"),
        (true, false) => format!("0.{fraction}"),
        (false, false) => format!("{whole}.{fraction}"),
    })
}

/// The `default` property of a field whose spec gives one: what a create
/// form opens with.
fn default(field: &Field) -> Option<String> {
    match &field.default {
        Some(toml::Value::String(text)) => Some(format!(
            "default: '{}',",
            text.replace('\\', "\\\\").replace('\'', "\\'")
        )),
        Some(toml::Value::Integer(number)) => Some(format!("default: {number},")),
        Some(toml::Value::Boolean(flag)) => Some(format!("default: {flag},")),
        _ => None,
    }
}

/// The `values` property of an enum's field, as the app's formatter lays it
/// out at the property's depth: on one line when it fits, and one value a
/// line when it does not.
fn values(values: &[String]) -> Vec<String> {
    /// The spaces before a property of a field in the generated file.
    const INDENT: usize = 8;

    let quoted: Vec<String> = values.iter().map(|value| format!("'{value}'")).collect();
    let line = format!("values: [{}],", quoted.join(", "));
    if INDENT + line.len() <= TS_WIDTH {
        return vec![line];
    }
    let mut out = vec!["values: [".to_owned()];
    out.extend(quoted.iter().map(|value| format!("    {value},")));
    out.push("],".to_owned());
    out
}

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
use crate::compose;
use crate::compose::ByHand;
use crate::compose::Library;
use crate::compose::Scope;
use crate::compose::Target;
use crate::engine::{self, Mode, Planned};
use crate::entity::{self, Field, Needs, Shared, Spec, Type, Write};
use crate::error::Error;
use crate::icons;
use crate::library;
use crate::list::Half;
use crate::module;
use crate::page;
use crate::part;
use crate::record;
use crate::render;
use crate::role;
use crate::role::Access;
use crate::rules;
use crate::shell;
use crate::surface::Served;

/// The output whose file says an entity has a crud.
const MARK: &str = "queries";

/// The name the edit form posts the row's version under, which no field
/// may have.
const VERSION: &str = "version";

/// The files the cruds share, which are no entity's.
const SHARED: [&str; 2] = ["core", "database"];

/// The model a crud's owner is.
const USER: &str = "User";

/// The largest whole number a page's JavaScript holds exactly, 2^53 - 1. A
/// row reaches the page as JSON, so a `bigint` past it would come back
/// from an edit form rounded.
const SAFE_INTEGER: i64 = 9_007_199_254_740_991;

/// The most digits of a `decimal` whose bound an `f64` still tells from
/// the next value up.
const EXACT_DIGITS: u32 = 15;

/// The `use` line of a list that names the row a reference points at.
pub(crate) const JSON: &str = "use serde_json::{Value, json};";

/// The `use` lines every crud has.
const USES: [&str; 6] = [
    "use laravel::http::{Next, Request, Response, middleware};",
    "use laravel::routing::Params;",
    "use laravel::model::{create, update};",
    "use laravel::pagination::Paginator;",
    "use laravel::validation::invalid;",
    "use serde::Serialize;",
];

/// The most characters a form takes for a `text`, whose column has no bound.
const TEXT_MAX: u32 = 65_535;

/// The rule that refuses the one character PostgreSQL keeps in no text.
const NO_NUL: &str = "not_regex(r\"\\x00\")";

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
    heading: String,
    /// One row's title: `Note`.
    one: String,
    /// One row, inside a sentence: `note`.
    lower: String,
    /// The rows, inside a sentence: `notes`.
    lower_list: String,
    /// The icon of its entry in the nav.
    icon: Option<String>,
    /// The group that entry stands in: the spec's, or the module's name.
    group: Option<String>,
    /// Whether its rows are no one's own, and who may do what is by role.
    shared: bool,
    /// The roles that may read them, as a Rust slice; none when any
    /// signed-in user may.
    reads: Option<String>,
    /// The same of those that may write them.
    writes: Option<String>,
    /// The same of those that may delete one.
    deletes: Option<String>,
    /// The roles its link in the nav is for, as JSON.
    links: Option<String>,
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
    /// Its list.
    list: Half,
    /// The name of what is asked of the list: `Search`.
    asked: &'static str,
    /// The name of what its page is given: `IndexProps`.
    props: &'static str,
    /// The type of the signed-in user.
    user: &'static str,
    /// The line of TypeScript that names the list's columns, in its order.
    columns_text: String,
    /// The fields its pages show, in the spec's order.
    fields: Vec<Input>,
    /// Those of them that are references.
    references: Vec<Reference>,
    /// Those of these that a form posts.
    chosen: Vec<Reference>,
    /// The fields that not all who may write a row may see, which each of
    /// those leaves as it is.
    kept: Vec<String>,
    /// What the rules of its fields need beside Laravel's.
    needs: Needs,
    /// Whether the choices of one are the user's own rows.
    scoped: bool,
    /// The unique indexes a post may break.
    uniques: Vec<Unique>,
    /// What keeps a row from being deleted.
    undeleted: Vec<Guarded>,
    /// What keeps one from being edited.
    unedited: Vec<Guarded>,
}

/// One guard of a crud's rows.
#[derive(Debug, Serialize)]
struct Guarded {
    /// The test, as Rust, that leaves the rows it keeps out of a statement.
    without: String,
    /// The field, and the values of it that keep a row, as `matches!` takes
    /// them.
    kept: String,
    /// The key of the form its reason is at: `id` for a delete's.
    at: String,
    /// The reason, as a Rust string.
    says: String,
}

/// A unique index, as the form is told of it.
#[derive(Debug, Serialize)]
struct Unique {
    /// The index's name, which the database gives with its refusal.
    index: String,
    /// The form's key its error is at.
    field: String,
    /// The error.
    message: String,
}

/// A field, or what it is of the row it points at, that not everyone who
/// opens a page may see.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Private {
    /// Its key in a row: `cost`, `supplier_id`, `supplier`.
    pub(crate) name: String,
    /// The roles that may, as a Rust slice.
    roles: String,
}

/// One reference of a crud, whose choices are the rows of another entity.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Reference {
    /// The relationship: `book`.
    pub(crate) relation: String,
    /// The column, which is the form's key: `book_id`.
    pub(crate) column: String,
    /// The other entity's model: `Book`.
    pub(crate) model: String,
    /// The field of its rows that names one: `title`.
    shows: String,
    /// The column naming a row's owner, whose rows alone are choices; none
    /// when every row is one.
    pub(crate) owner: Option<String>,
    /// Whether the form may leave it out.
    optional: bool,
    /// Whether a form posts it.
    posted: bool,
    /// The reference inside a sentence: `book`.
    lower: String,
    /// What a list is sent of the row it points at, as Rust: its name alone.
    named: String,
}

/// One field of a crud.
#[derive(Debug, Serialize)]
pub(crate) struct Input {
    /// The column, which is the form's key and the row's.
    pub(crate) name: String,
    /// The label.
    label: String,
    /// The spec's type.
    pub(crate) ty: &'static str,
    /// Whether a form must give a value.
    required: bool,
    /// Whether a form posts it.
    posted: bool,
    /// Whether the list shows it.
    pub(crate) list: bool,
    /// Further lines of the TypeScript field: `max`, `values`.
    extra: Vec<String>,
    /// The type of the input struct's field.
    pub(crate) rust: String,
    /// The type of the model's field.
    held: String,
    /// The attributes above it.
    attributes: Vec<String>,
}

impl Input {
    /// Makes it one of the app's roles, as `resources/js/types/roles.ts` names
    /// them, in place of the text it is stored as.
    pub(crate) fn name_roles(&mut self) {
        self.ty = Type::Enum.name();
        self.extra = vec!["values: roles,".to_owned()];
    }
}

/// What the module's template is given.
#[derive(Debug, Serialize)]
struct Module<'cruds> {
    /// Each entity that has a crud.
    cruds: &'cruds [Crud],
    /// Whether a route of one is for some roles.
    only: bool,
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
    let alone = plan(root, &recipe, &[(path.as_str(), spec)], &listed)?;
    record::absent(root, &format!("make:crud {name}"), &alone)?;
    let mut plan = plan(root, &recipe, &with, &listed)?;
    plan.extend(module::current(root, &entities, &cruds)?);
    // A list of these rows now links each to its page.
    plan.extend(page::given(root, &listed, &with)?);
    engine::apply(root, &icons::with(root, plan)?, mode)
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

/// The routes each crud of `cruds` writes for a page. The one that deletes a
/// row serves none.
pub(crate) fn served(cruds: &[Listed<'_>]) -> Vec<Served> {
    /// Each method, what follows the table in its path, its function, and
    /// its page.
    const ROUTES: [(&str, &str, &str, &str); 6] = [
        ("GET", "", "index", "Index"),
        ("GET", "/create", "create", "Create"),
        ("POST", "", "store", "Create"),
        ("GET", "/{id}", "show", "Show"),
        ("GET", "/{id}/edit", "edit", "Edit"),
        ("PUT", "/{id}/edit", "update", "Edit"),
    ];
    cruds
        .iter()
        .flat_map(|(_, spec)| {
            let table = &spec.table;
            ROUTES.map(|(method, rest, function, page)| Served {
                method,
                uri: format!("/{table}{rest}"),
                handler: format!("{table}::{function}"),
                roles: spec.access.as_ref().map_or_else(Vec::new, |shared| {
                    let access = match function {
                        "index" | "show" => &shared.read,
                        _ => &shared.write,
                    };
                    access.roles().to_vec()
                }),
                page: format!("{table}/{page}"),
            })
        })
        .collect()
}

/// What `regenerate` writes for the cruds: the whole plan of every entity
/// that has one, and nothing in an app that never had one.
///
/// # Errors
///
/// [`Error::Specs`] when an entity that has a crud can no longer have one.
pub(crate) fn current(root: &Path, entities: &[Listed<'_>]) -> Result<Vec<Planned>, Error> {
    let recipe = catalog::recipe("crud")?;
    let with = with(root, entities)?;
    let mut out = plan(root, &recipe, &with, entities)?;
    // Where the last crud is gone, what declared them is rewritten empty.
    let modules = module::names(root)?;
    for within in std::iter::once(None).chain(modules.iter().map(|name| Some(name.as_str()))) {
        let listing = module::place(within, &recipe.output("module")?.path);
        let emptied = !with.iter().any(|(path, _)| module::of(path) == within)
            && engine::read(&root.join(listing))?.is_some();
        if emptied {
            out.extend(half(
                root,
                &recipe,
                &Library::default(),
                within,
                &[],
                entities,
            )?);
        }
    }
    Ok(out)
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

/// The entity a reference to `to` is of, with the field that names one of
/// its rows: its first `string` every row has. None when `to` is no entity,
/// or has no such field.
fn named<'specs>(to: &str, all: &[Listed<'specs>]) -> Option<(&'specs Spec, &'specs str)> {
    let (_, spec) = all.iter().find(|(_, spec)| spec.name == to)?;
    let shows = spec
        .fields
        .iter()
        .find(|(_, field)| field.ty == Type::String && !field.optional && field.read.is_none())?;
    Some((spec, shows.0.as_str()))
}

/// Why the entity at `path` cannot have a crud, one line each; none when it
/// can. `all` are the app's entities, `roles` its roles, and
/// `checks` its checks.
fn problems(
    path: &str,
    spec: &Spec,
    all: &[Listed<'_>],
    roles: &[String],
    checks: &[String],
) -> Vec<String> {
    let mut out = part::unchecked(&spec.fields, checks);
    if module::of(path).is_some() && spec.fields.iter().any(|(_, field)| field.check.is_some()) {
        out = vec!["a field names a `check`, which is the app's and no module sees".to_owned()];
    }
    for line in &mut out {
        line.insert_str(0, &format!("{path}: "));
    }
    if let Some(shared) = &spec.access {
        if let Some(module) = module::of(path) {
            out.push(format!(
                "{path}: it has an `[access]`, and the module `{module}` knows a user by id and \
                 not by role; make the entity in the app, or give it an `owner`"
            ));
        }
        for (key, access) in shared.all() {
            let found = access.problems(&format!("access.{key}"), roles);
            out.extend(found.into_iter().map(|line| format!("{path}: {line}")));
        }
    }
    out.extend(strangers(path, spec, roles));
    let owner = spec.owner.as_deref();
    match owner.and_then(|name| spec.field(name)) {
        None if spec.access.is_some() => {}
        None => out.push(format!(
            "{path}: it has no `owner` and no `[access]`; name the field that references \
             `{USER}` as `owner` when each row is a user's own, or say who may `read`, `write` \
             and `delete` them in `[access]` when they are the business's"
        )),
        Some(field) if field.to.as_deref() != Some(USER) => out.push(format!(
            "{path}: its owner references `{}`; a crud's owner is a `{USER}`",
            field.to.as_deref().unwrap_or_default()
        )),
        Some(_) => {}
    }
    let file = spec.file();
    if SHARED.contains(&file.as_str()) {
        out.push(format!(
            "{path}: its crud would be `src/crud/{file}.rs`, which every crud shares"
        ));
    }
    for (name, field) in &spec.fields {
        if name == VERSION {
            out.push(format!(
                "{path}: field `{VERSION}` has the name the edit form posts the row's version under"
            ));
        }
        let reason = match field.ty {
            Type::Json => "a form has no control for one",
            Type::Reference
                if Some(name.as_str()) != owner
                    && named(field.to.as_deref().unwrap_or_default(), all).is_none() =>
            {
                "its choices are named by a `string` field that every row of an entity has and \
                 everyone who reads it sees, and what it references has none or is no entity"
            }
            Type::String
            | Type::Text
            | Type::Int
            | Type::Bigint
            | Type::Decimal
            | Type::Bool
            | Type::Date
            | Type::Datetime
            | Type::Enum
            | Type::Reference => continue,
        };
        out.push(format!(
            "{path}: field `{name}` is a `{}`, which a crud cannot take: {reason}",
            field.ty.name()
        ));
    }
    out.extend(shown(path, spec, all));
    if let Some(list) = &spec.list {
        let problems = list.own_problems(spec, all);
        out.extend(problems.into_iter().map(|line| format!("{path}: {line}")));
    }
    out
}

/// A line for each role that may see a field of `spec`, at `path`, and is none
/// of `roles`.
pub(crate) fn strangers(path: &str, spec: &Spec, roles: &[String]) -> Vec<String> {
    let named = spec.fields.iter().filter_map(|(name, field)| {
        let read = field.read.as_ref()?;
        Some(read.problems(&format!("fields.{name}.read"), roles))
    });
    named
        .flatten()
        .map(|line| format!("{path}: {line}"))
        .collect()
}

/// The fields of `spec` that not all of `audience`, who open a page, may see.
/// A reference is two: its column, and the row it points at.
pub(crate) fn private(spec: &Spec, audience: &Access) -> Vec<Private> {
    let mut out = Vec::new();
    for (name, field) in &spec.fields {
        let read = field.read.as_ref().filter(|read| !audience.is_within(read));
        let Some(roles) = read.and_then(Access::rust) else {
            continue;
        };
        let column = field.column(name);
        if column != *name {
            out.push(Private {
                name: name.clone(),
                roles: roles.clone(),
            });
        }
        out.push(Private {
            name: column,
            roles,
        });
    }
    out
}

/// The names of the `fields` that are `private`.
pub(crate) fn unsent<'fields>(fields: &'fields [Input], private: &[Private]) -> Vec<&'fields str> {
    fields
        .iter()
        .map(|one| one.name.as_str())
        .filter(|name| private.iter().any(|field| field.name == *name))
        .collect()
}

/// A line for each reference of `spec` whose rows fewer may read than may
/// read its own: its pages and its form show those rows by name.
fn shown(path: &str, spec: &Spec, all: &[Listed<'_>]) -> Vec<String> {
    let own = spec
        .access
        .as_ref()
        .map_or(&Access::User, |shared| &shared.read);
    let mut out = Vec::new();
    for (name, field) in &spec.fields {
        let target = all
            .iter()
            .find(|(_, other)| field.to.as_ref() == Some(&other.name))
            .and_then(|(_, other)| other.access.as_ref().map(|shared| (&other.name, shared)));
        if let Some((to, shared)) = target
            && !own.is_within(&shared.read)
        {
            out.push(format!(
                "{path}: its rows are read by {own} and its field `{name}` shows a row of `{to}` \
                 by name, which {} may read; let no one read these who may not read those",
                shared.read
            ));
        }
    }
    out
}

/// Everything the recipe writes for the entities `with`, in path order,
/// which each have a crud or are being given one. `all` are the app's
/// entities, which a reference may be of.
///
/// # Errors
///
/// [`Error::Specs`] naming each entity that cannot have a crud.
fn plan(
    root: &Path,
    recipe: &Recipe,
    with: &[Listed<'_>],
    all: &[Listed<'_>],
) -> Result<Vec<Planned>, Error> {
    if with.is_empty() {
        return Ok(Vec::new());
    }
    let library = library::shelf(root, &[])?;
    let roles = role::names(root)?;
    let checks = part::checks(root)?;
    let refused: Vec<String> = with
        .iter()
        .flat_map(|(path, spec)| problems(path, spec, all, &roles, &checks))
        .collect();
    if !refused.is_empty() {
        return Err(Error::Specs(refused));
    }
    let mut out = Vec::new();
    for side in with.chunk_by(|(left, _), (right, _)| module::of(left) == module::of(right)) {
        let within = side.first().and_then(|(path, _)| module::of(path));
        out.extend(half(root, recipe, &library, within, side, all)?);
    }
    Ok(out)
}

/// The four pages of `crud`, of the app or of the module `within`: each one's spec, and the React file it composes.
///
/// # Errors
///
/// What [`compose::fixed`] returns.
fn pages(
    root: &Path,
    recipe: &Recipe,
    library: &Library,
    within: Option<&str>,
    crud: &Crud,
) -> Result<Vec<Planned>, Error> {
    /// What the list's page is given.
    const LIST: [&str; 6] = ["rows", "search", "filters", "options", "order", "totals"];
    /// What a form's page is given.
    const FORM: [&str; 4] = ["row", "version", "stale", "choices"];
    /// Each page, what follows the table in its route, the type of its props,
    /// and what it is given.
    const PAGES: [(&str, &str, &str, &[&str]); 4] = [
        ("Index", "", "IndexProps", &LIST),
        ("Show", "/{id}", "ShowProps", &["row"]),
        ("Create", "/create", "FormProps", &FORM),
        ("Edit", "/{id}/edit", "FormProps", &FORM),
    ];
    let mut out = Vec::new();
    for (name, rest, props, given) in PAGES {
        let may = (crud.shared && props != "FormProps").then_some("may");
        let id = name.to_lowercase();
        let names = [("file", crud.file.as_str()), ("table", crud.table.as_str())];
        let mut spec = rendered(recipe, recipe.output(&format!("{id}-spec"))?, &names, crud)?;
        // A page names its spec's path, and the spec of a module's is in it.
        spec.path = module::place(within, &spec.path);
        let scope = Scope {
            half: Some((
                format!("@/crud/{}", crud.file),
                vec![
                    "columns", "fields", "filters", "labels", "path", "sorts", "totals",
                ],
            )),
            props: Some((
                props,
                given
                    .iter()
                    .copied()
                    .chain(may)
                    .map(|name| match (props, name) {
                        // The file names the filters and the totals themselves so.
                        ("IndexProps", "filters") => (name, "values"),
                        ("IndexProps", "totals") => (name, "sums"),
                        _ => (name, name),
                    })
                    .collect(),
            )),
            ..Scope::default()
        };
        let target = Target {
            name,
            command: "ignibyte make:crud",
            recipe: &recipe.id,
            path: render::path(recipe, &recipe.output(&format!("{id}-page"))?.path, &names)?,
            route: Some(&format!("/{}{rest}", crud.table)),
            by_hand: ByHand::Kept,
        };
        let page = compose::fixed(root, &spec, target, library, &scope)?;
        out.extend([spec, page]);
    }
    Ok(out)
}

/// [`plan`], for the entities `with` of the app or of the module `within`. A
/// module's provider calls its cruds' routes and the app's `modules` prop
/// lists them, so the wires are the app's alone.
fn half(
    root: &Path,
    recipe: &Recipe,
    library: &Library,
    within: Option<&str>,
    with: &[Listed<'_>],
    all: &[Listed<'_>],
) -> Result<Vec<Planned>, Error> {
    let cruds: Vec<Crud> = with
        .iter()
        .filter_map(|(path, spec)| crud(path, spec, all))
        .collect();
    let mut out = Vec::new();
    let mut composed = Vec::new();
    let mut modules = String::new();
    for crud in &cruds {
        let names = [("file", crud.file.as_str()), ("table", crud.table.as_str())];
        for id in [MARK, "fields", "handlers"] {
            out.push(rendered(recipe, recipe.output(id)?, &names, crud)?);
        }
        composed.extend(pages(root, recipe, library, within, crud)?);
        modules.push_str(&format!("pub mod {};\n", crud.table));
    }
    for id in SHARED {
        out.push(shell::planned(recipe, recipe.output(id)?)?);
    }
    out.push(rendered(
        recipe,
        recipe.output("module")?,
        &[],
        &Module {
            cruds: &cruds,
            only: cruds.iter().any(|crud| {
                crud.reads
                    .as_ref()
                    .or(crud.writes.as_ref())
                    .or(crud.deletes.as_ref())
                    .is_some()
            }),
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
    out.extend(composed);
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

/// The reference `name` of an entity, which is `field`; none for a field
/// that is no reference to one of `all`.
pub(crate) fn reference(name: &str, field: &Field, all: &[Listed<'_>]) -> Option<Reference> {
    let (spec, shows) = named(field.to.as_deref()?, all)?;
    Some(Reference {
        relation: name.to_owned(),
        column: field.column(name),
        model: spec.name.clone(),
        shows: shows.to_owned(),
        owner: spec.owner.as_ref().map(|owner| format!("{owner}_id")),
        optional: field.optional,
        posted: field.is_posted(),
        lower: name.replace('_', " "),
        named: if field.optional {
            format!("json!(row.{name}.as_ref().map(|named| json!({{ {shows:?}: named.{shows} }})))")
        } else {
            format!("json!({{ {shows:?}: row.{name}.{shows} }})")
        },
    })
}

/// What the templates are given for the entity at `path`, one of `all`.
fn crud(path: &str, spec: &Spec, all: &[Listed<'_>]) -> Option<Crud> {
    let relation = spec.owner.clone().unwrap_or_default();
    let mut uses = USES.map(str::to_owned).to_vec();
    let within = module::of(path).is_some();
    let mut models = vec![spec.name.clone()];
    if !within {
        models.push(USER.to_owned());
        uses.push("use laravel::auth::Authenticated;".to_owned());
    }
    let mut fields = Vec::new();
    let mut references = Vec::new();
    let readers = spec.readers();
    let mut list = spec
        .list
        .clone()
        .unwrap_or_default()
        .half(spec, all, readers)?;
    // Its other pages show the fields its list does not.
    list.private = private(spec, readers);
    let posted = spec.fields.iter().filter(|(name, _)| *name != relation);
    for (name, field) in posted {
        // What no form posts and no row of the list has is the model's alone.
        let named = field.is_posted() || list.columns().any(|one| one == field.column(name));
        match field.ty {
            Type::Enum if named => models.push(entity::enum_name(spec, name)),
            Type::Reference => references.extend(reference(name, field, all)),
            _ => {}
        }
        if field.is_posted() {
            uses.extend(field.rule_use().map(str::to_owned));
        }
        uses.extend(used(field.ty).filter(|_| named).map(str::to_owned));
        fields.push(input(spec, name, field, references.last()));
    }
    let columns: Vec<usize> = list
        .columns()
        .filter_map(|column| fields.iter().position(|field| field.name == column))
        .collect();
    for (at, field) in fields.iter_mut().enumerate() {
        field.list = columns.contains(&at);
    }
    list.private_text = rules::union("Private", &unsent(&fields, &list.private));
    uses.extend(list.uses());
    let has_json = uses.iter().any(|line| line == JSON);
    if !list.private.is_empty() && !has_json {
        uses.push("use serde_json::Value;".to_owned());
    }
    models.extend(list.models());
    let guarded = spec.guards.iter();
    models.extend(guarded.map(|guard| entity::enum_name(spec, &guard.field)));
    let [reads, writes, deletes] = roles(spec);
    uses.sort();
    uses.dedup();
    models.extend(references.iter().map(|reference| reference.model.clone()));
    let file = spec.file();
    let lower = file.replace('_', " ");
    let lower_list = spec.table.replace('_', " ");
    Some(Crud {
        spec: path.to_owned(),
        name: spec.name.clone(),
        heading: rules::sentence(&lower_list),
        icon: spec.icon.clone(),
        group: spec
            .group
            .clone()
            .or_else(|| module::of(path).map(rules::sentence)),
        one: rules::sentence(&lower),
        lower,
        lower_list,
        shared: spec.access.is_some(),
        reads,
        writes,
        deletes,
        links: spec.access.as_ref().and_then(|shared| shared.read.json()),
        owner: format!("{relation}_id"),
        undeleted: guards(spec, Write::Delete),
        unedited: guards(spec, Write::Edit),
        uniques: uniques(spec, &relation),
        relation,
        uses,
        module: within,
        models: braced(models),
        list,
        asked: "Search",
        props: "IndexProps",
        user: if within { "Owner" } else { USER },
        columns_text: rules::constant("columns", columns.iter().map(|at| format!("fields[{at}]"))),
        fields,
        scoped: references
            .iter()
            .any(|reference| reference.posted && reference.owner.is_some()),
        chosen: references
            .iter()
            .filter(|one| one.posted)
            .cloned()
            .collect(),
        needs: Needs::of(&spec.fields),
        kept: kept(spec),
        references,
        table: spec.table.clone(),
        file,
    })
}

/// The roles that may read, write and delete the rows of `spec`, each as a Rust
/// slice; none where any signed-in user may.
fn roles(spec: &Spec) -> [Option<String>; 3] {
    let named = |of: fn(&Shared) -> &Access| spec.access.as_ref().and_then(|one| of(one).rust());
    [
        named(|shared| &shared.read),
        named(|shared| &shared.write),
        named(|shared| &shared.delete),
    ]
}

/// `models`, each once, as a `use` line names them.
fn braced(mut models: Vec<String>) -> String {
    models.sort();
    models.dedup();
    match models.as_slice() {
        [model] => model.clone(),
        models => format!("{{{}}}", models.join(", ")),
    }
}

/// The columns of `spec` a form posts that not all who may write a row may
/// see.
fn kept(spec: &Spec) -> Vec<String> {
    spec.fields
        .iter()
        .filter(|(_, field)| field.is_posted() && spec.is_written_unseen(field))
        .map(|(name, field)| field.column(name))
        .collect()
}

/// The guards of `spec` that keep a row from `write`.
fn guards(spec: &Spec, write: Write) -> Vec<Guarded> {
    // A reason is at a field the form has, where the page shows it.
    let posted = spec.fields.iter().find(|(_, field)| field.is_posted());
    spec.guards
        .iter()
        .filter(|guard| guard.on.contains(&write))
        .map(|guard| {
            let (name, ty) = (&guard.field, entity::enum_name(spec, &guard.field));
            let values: Vec<String> = guard
                .is
                .iter()
                .map(|value| format!("{ty}::{}", rules::pascal(value)))
                .collect();
            let without: Vec<String> = values
                .iter()
                .map(|value| format!("{}::{name}.ne({value})", spec.name))
                .collect();
            let at = match (write, spec.field(name), posted) {
                (Write::Delete, _, _) => "id".to_owned(),
                (Write::Edit, Some(field), Some((other, first))) if !field.is_posted() => {
                    first.column(other)
                }
                (Write::Edit, _, _) => name.clone(),
            };
            Guarded {
                without: without.join(" & "),
                kept: format!("row.{name}, {}", values.join(" | ")),
                at,
                says: entity::quote(&guard.says),
            }
        })
        .collect()
}

/// What the form says for each unique index of `spec`, whose owner is the
/// field `owner`: the error is at the first field the form posts.
fn uniques(spec: &Spec, owner: &str) -> Vec<Unique> {
    let posted = |name: &String| name != owner && spec.field(name).is_some_and(Field::is_posted);
    spec.indexes
        .iter()
        .filter(|index| index.unique)
        .filter_map(|index| {
            let named: Vec<&String> = index.fields.iter().filter(|name| posted(name)).collect();
            let first = named.first().copied();
            let at = first.or_else(|| {
                spec.fields
                    .iter()
                    .map(|(name, _)| name)
                    .find(|name| posted(name))
            })?;
            let words: Vec<String> = named
                .iter()
                .map(|name| {
                    let label = spec.field(name).and_then(|field| field.label.clone());
                    label.unwrap_or_else(|| name.replace('_', " "))
                })
                .collect();
            Some(Unique {
                index: entity::unique_name(spec, index),
                field: spec.field(at)?.column(at),
                message: match words.as_slice() {
                    [] => "You have one already, and may have no other.".to_owned(),
                    [word] => format!("The {word} has already been taken."),
                    words => format!("The same {} have already been taken.", words.join(" and ")),
                },
            })
        })
        .collect()
}

/// The `use` line the Rust type of a form's field of type `ty` needs.
pub(crate) const fn used(ty: Type) -> Option<&'static str> {
    match ty {
        Type::Decimal => Some("use laravel::numeric::Decimal;"),
        Type::Date => Some("use laravel::time::civil::Date;"),
        Type::Datetime => Some("use laravel::time::Timestamp;"),
        _ => None,
    }
}

/// The field `name` of `spec` as a form posts it and a page shows it, with
/// the `reference` it is when it is one.
pub(crate) fn input(
    spec: &Spec,
    name: &str,
    field: &Field,
    reference: Option<&Reference>,
) -> Input {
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
            let max = field.longest();
            rules.push(format!("max_length({max})"));
            rules.push(NO_NUL.to_owned());
            extra.push(format!("max: {max},"));
            "String".to_owned()
        }
        Type::Text => {
            rules.push(format!("max_length({TEXT_MAX})"));
            rules.push(NO_NUL.to_owned());
            extra.push(format!("max: {TEXT_MAX},"));
            "String".to_owned()
        }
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
        // The type reads a moment with its offset, and refuses any other.
        Type::Datetime => "Timestamp".to_owned(),
        Type::Reference => {
            if field.label.is_none() {
                rules.push(format!("label = \"{}\"", name.replace('_', " ")));
            }
            if let Some(reference) = reference {
                extra.push(format!("relation: '{}',", reference.relation));
                extra.push(format!("shows: '{}',", reference.shows));
            }
            "u64".to_owned()
        }
        // `problems` refuses one before a plan is made.
        Type::Json => "serde_json::Value".to_owned(),
    };
    rules.extend(field.rules());
    if let Some(label) = &field.label {
        rules.push(format!("label = \"{label}\""));
    }
    extra.extend(field.shown());
    let mut attributes = Vec::new();
    if field.lower {
        attributes.push("#[transform(lowercase)]".to_owned());
    }
    if answered {
        attributes.push("#[serde(default)]".to_owned());
    }
    if !rules.is_empty() {
        attributes.push(format!("#[validate({})]", rules.join(", ")));
    }
    Input {
        name: field.column(name),
        label: field.called(name),
        ty: field.ty.name(),
        required,
        posted: field.is_posted(),
        list: !matches!(field.ty, Type::Text | Type::Json),
        extra: {
            extra.extend(default(field));
            if !field.is_posted() {
                extra.push("posted: false,".to_owned());
            }
            extra
        },
        held: if field.optional {
            format!("Option<{base}>")
        } else {
            base.clone()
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
        Some(toml::Value::String(text)) => Some(format!("default: {},", rules::literal(text))),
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
    if INDENT + line.len() <= rules::TS_WIDTH {
        return vec![line];
    }
    let mut out = vec!["values: [".to_owned()];
    out.extend(quoted.iter().map(|value| format!("    {value},")));
    out.push("],".to_owned());
    out
}

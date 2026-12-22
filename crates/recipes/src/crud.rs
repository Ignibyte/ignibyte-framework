//! The `crud` recipe: `ignibyte make:crud` writes an entity's list, show,
//! create, edit and delete in two halves. The handlers and the specs of the
//! four pages are seams, written once. The inputs, the queries and what the
//! pages show are generated from the entity's spec, and `ignibyte regenerate`
//! keeps them current.
//!
//! Nothing records that the command ran: an entity has a crud when its
//! generated Rust file exists.

use std::path::Path;

use serde::Serialize;

use crate::action;
use crate::catalog;
use crate::catalog::Recipe;
use crate::compose;
use crate::compose::Library;
use crate::compose::Target;
use crate::engine;
use crate::engine::Mode;
use crate::engine::Planned;
use crate::entity;
use crate::entity::Field;
use crate::entity::Needs;
use crate::entity::Shared;
use crate::entity::Spec;
use crate::entity::Type;
use crate::entity::Write;
use crate::error::Error;
use crate::frame::Framed;
use crate::frame::Link;
use crate::icons;
use crate::library;
use crate::list::Half;
use crate::members;
use crate::module;
use crate::outputs;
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

/// The name the edit form posts the marks of what it opened with under, which no
/// field may have either.
const SEEN: &str = "seen";

/// The files the cruds share, which are no entity's.
const SHARED: [&str; 2] = ["core", "database"];

/// The model a crud's owner is.
const USER: &str = "User";

/// The field of a user that names them: Laravel's starter gives every user one.
const MEMBER_NAME: &str = "name";

/// The largest whole number the database and a browser's script hold alike,
/// 2^53 - 1.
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

/// The longest text a reference that searches is posted: longer than any name a
/// `string` holds, 255 characters, with a space, `#` and an id of twenty digits.
const FOUND_MAX: u32 = 300;

/// The kilobytes in a megabyte.
const KILOBYTES: u32 = 1024;

/// What a crud's half needs beside [`USES`] when its entity keeps files.
const HOLDING: [&str; 4] = [
    "use laravel::db;",
    "use laravel::http::Redirect;",
    "use laravel::http::UploadedFile;",
    "use laravel::validation::Valid;",
];

/// The most characters a form takes for a `text`, whose column has no bound.
const TEXT_MAX: u32 = 65_535;

/// The rule that refuses the one character PostgreSQL keeps in no text.
const NO_NUL: &str = "not_regex(r\"\\x00\")";

/// An entity as the recipe reads it: its spec's path, and the spec.
pub(crate) type Listed<'specs> = (&'specs str, &'specs Spec);

/// What an entity's templates are given.
/// What a crud's rows are when they are no one's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Rows {
    /// Rows by the roles, as many as are written.
    Many,
    /// One row alone, which its migration writes.
    One,
}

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
    /// The path of its form for a new row; none when it has none.
    creates: Option<String>,
    /// One row, inside a sentence: `note`.
    lower: String,
    /// The rows, inside a sentence: `notes`.
    lower_list: String,
    /// Whether its rows are no one's own, and who may do what is by role:
    /// `many`, or `one` for a single entity, shown and edited at its own path.
    shared: Option<Rows>,
    /// The roles that may read them, as a Rust slice; none when any
    /// signed-in user may.
    reads: Option<String>,
    /// The same of those that may write them.
    writes: Option<String>,
    /// The same of those that may delete one.
    deletes: Option<String>,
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
    /// The type of the signed-in user.
    user: &'static str,
    /// The fields its pages show, in the spec's order.
    fields: Vec<Input>,
    /// Whether one of them is a number.
    units: bool,
    /// Those of them that are references.
    references: Vec<Reference>,
    /// Those of these that a form posts and offers all the choices of.
    chosen: Vec<Reference>,
    /// Those that a form posts, whose control searches the choices.
    finds: Vec<Reference>,
    /// The fields that not all who may write a row may see, which each of
    /// those leaves as it is.
    kept: Vec<String>,
    /// What the rules of its fields need beside Laravel's.
    needs: Needs,
    /// The unique indexes a post may break.
    uniques: Vec<Unique>,
    /// What keeps a row from being deleted.
    undeleted: Vec<Guarded>,
    /// What keeps one from being edited.
    unedited: Vec<Guarded>,
    /// The function that says which of the app's actions may be done to a row;
    /// none when none is on one.
    offers: Option<String>,
    /// Its fields of files.
    holding: Vec<Holding>,
    /// Whether a field of files says who may write it.
    written: bool,
    /// The lists of the rows of other entities that name a row of it.
    referred: Vec<Listing>,
    /// The column of a turned-off member, when it names a member of the staff
    /// in an app whose members may be turned off: a new choice is then an
    /// active member, and a row keeps the one it names.
    off: Option<&'static str>,
}

/// A list of the rows of another entity that name a row, as the crud's page of
/// the row shows it (`[[referred]]`).
#[derive(Clone, Debug, Serialize)]
struct Listing {
    /// The function that reads it: `parcels_by_task`.
    function: String,
    /// The model of the rows: `Parcel`.
    model: String,
    /// The reference that names the row, in words: `task`.
    by: String,
    /// Its column: `task_id`.
    column: String,
    /// The column of the rows' owner, whose own alone are listed; none when
    /// they are no one's.
    owner: Option<String>,
    /// Whether some roles alone may read the rows: `READ` of their crud.
    reads: bool,
    /// The module of their crud: `parcel`.
    file: String,
    /// What it is called, as a Rust string.
    label: String,
    /// What it says when no row names the row, as a Rust string.
    empty: String,
    /// The columns, as a Rust array of names.
    columns: String,
    /// The address the rows' pages are under: `/parcels`.
    address: String,
    /// How many it shows.
    most: u32,
}

/// The lists `spec`'s `[[referred]]` say, of `all`'s entities.
fn listings(spec: &Spec, all: &[Listed<'_>]) -> Vec<Listing> {
    let mut out = Vec::new();
    for referred in &spec.referred {
        let Some((_, from)) = all.iter().find(|(_, one)| one.name == referred.from) else {
            continue;
        };
        let Some(by) = from.field(&referred.by) else {
            continue;
        };
        let label = referred.called(from);
        let columns: Vec<String> = referred
            .columns
            .iter()
            .map(|one| format!("{one:?}"))
            .collect();
        out.push(Listing {
            function: format!("{}_by_{}", from.table, referred.by),
            model: from.name.clone(),
            by: referred.by.replace('_', " "),
            column: by.column(&referred.by),
            owner: from.owner.as_ref().map(|owner| format!("{owner}_id")),
            reads: roles(from)[0].is_some(),
            file: from.file(),
            empty: entity::quote(&format!("No {} yet.", label.to_lowercase())),
            label: entity::quote(&label),
            columns: format!("[{}]", columns.join(", ")),
            address: format!("/{}", from.table),
            most: referred.most.unwrap_or(entity::MOST),
        });
    }
    out
}

/// Why the `[[referred]]` of the entity at `path` cannot be listed on its crud's
/// page, each line naming the spec; `with` are the entities that have a crud.
fn unlisted(
    root: &Path,
    path: &str,
    spec: &Spec,
    with: &[Listed<'_>],
    all: &[Listed<'_>],
) -> Vec<String> {
    let mut out = Vec::new();
    for referred in &spec.referred {
        let from = all.iter().find(|(_, one)| one.name == referred.from);
        let crudded = from.is_some_and(|(from_path, from)| {
            with.iter().any(|(_, one)| one.name == from.name)
                || root
                    .join(module::place(
                        module::of(from_path),
                        &format!("src/crud/{}.rs", from.file()),
                    ))
                    .is_file()
        });
        let mut lines = referred.problems(spec, from.map(|(_, one)| *one), crudded);
        if from.is_some_and(|(from_path, _)| module::of(from_path) != module::of(path)) {
            lines.push(format!(
                "the `[[referred]]` from `{}` crosses a module's boundary",
                referred.from
            ));
        }
        out.extend(lines.into_iter().map(|line| format!("{path}: {line}")));
    }
    out
}

/// A field of files of a crud's entity, as its routes and handlers take it.
#[derive(Debug, Serialize)]
struct Holding {
    /// The field, and its column: `photos`.
    name: String,
    /// What its form posts: `AddPhotos`.
    input: String,
    /// Its kinds, as Laravel's `mimes` takes them: `"jpg", "png"`.
    kinds: String,
    /// The largest file, in kilobytes.
    kilobytes: u32,
    /// The largest form its route reads, in megabytes: a file's largest, and a
    /// megabyte more for the rest of the form.
    megabytes: u32,
    /// How many it holds.
    most: u32,
    /// Who may add a file and remove one, as a Rust slice, when it says so;
    /// who may write the row when not.
    write: Option<String>,
}

impl Holding {
    /// The field `name`, which is `field`; none for one that holds no file.
    fn of(name: &str, field: &Field) -> Option<Self> {
        if !entity::is_files(field.ty) {
            return None;
        }
        let kinds = field.kinds.iter().flatten().map(|kind| format!("{kind:?}"));
        let kinds: Vec<String> = kinds.collect();
        let kilobytes = field.largest.as_deref().and_then(entity::kilobytes)?;
        Some(Self {
            name: name.to_owned(),
            input: format!("Add{}", rules::pascal(name)),
            kinds: kinds.join(", "),
            kilobytes,
            megabytes: kilobytes.div_ceil(KILOBYTES).saturating_add(1),
            most: field.most.unwrap_or(1),
            write: field.write.as_ref().and_then(Access::rust),
        })
    }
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
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Unique {
    /// The index's name, which the database gives with its refusal.
    pub(crate) index: String,
    /// The form's key its error is at.
    pub(crate) field: String,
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
    pub(crate) shows: String,
    /// The column naming a row's owner, whose rows alone are choices; none
    /// when every row is one.
    pub(crate) owner: Option<String>,
    /// Whether the form may leave it out.
    pub(crate) optional: bool,
    /// Whether a form posts it.
    posted: bool,
    /// The reference inside a sentence: `book`.
    pub(crate) lower: String,
    /// What a list is sent of the row it points at, as Rust: its name alone.
    named: String,
    /// Whether it refers to a member of the app's staff: a user with one of its
    /// roles, whom alone it offers.
    pub(crate) members: bool,
    /// For one whose control searches, what follows the table in the path that
    /// answers its choices: `choices/book`; none for one that offers them all.
    pub(crate) found: Option<String>,
}

/// One field of a crud, or of a form.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Input {
    /// The column, which is the form's key and the row's.
    pub(crate) name: String,
    /// The name of its constant: `DUE_ON`.
    pub(crate) constant: String,
    /// What its constant is: a page's `Field`, as Rust.
    pub(crate) said: String,
    /// The spec's type.
    pub(crate) ty: &'static str,
    /// Whether every row has a value.
    required: bool,
    /// Whether a form posts it.
    posted: bool,
    /// The type of the input struct's field.
    rust: String,
    /// The type of the model's field.
    held: String,
    /// The attributes above it.
    attributes: Vec<String>,
}

impl Input {
    /// Whether it is a number, which says what it counts.
    pub(crate) fn is_number(&self) -> bool {
        [Type::Int, Type::Bigint, Type::Decimal]
            .iter()
            .any(|ty| ty.name() == self.ty)
    }

    /// Makes it one of the app's roles, as `src/roles/` lists them, in place of
    /// the text it is stored as.
    pub(crate) fn name_roles(&mut self) {
        self.ty = Type::Enum.name();
        self.said = format!(
            "Field::new({}, \"Role\", Kind::Choice(Role::CHOICES))",
            entity::quote(&self.name)
        );
    }
}

/// What the cruds of an app come to.
#[derive(Debug, Default)]
pub(crate) struct Cruds {
    /// Everything they write.
    pub(crate) plan: Vec<Planned>,
    /// The link in the nav to each one's list.
    pub(crate) links: Vec<Link>,
    /// Their pages whose layout is not the app's.
    pub(crate) framed: Vec<Framed>,
}

/// What the module's template is given.
#[derive(Debug, Serialize)]
struct Module<'cruds> {
    /// Each entity that has a crud.
    cruds: &'cruds [Crud],
    /// Whether a route of one is for some roles.
    only: bool,
    /// Whether one keeps files.
    files: bool,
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
    let alone = plan(root, &recipe, &[(path.as_str(), spec)], &listed)?;
    record::absent(root, &format!("make:crud {name}"), &alone.plan)?;
    let cruds = plan(root, &recipe, &with, &listed)?;
    let pages = page::beside(root, &listed, &cruds)?;
    let mut plan = cruds.plan;
    plan.extend(pages);
    if module::of(path).is_some() {
        let paths: Vec<&str> = listed.iter().map(|(path, _)| *path).collect();
        let cruds: Vec<&str> = with.iter().map(|(path, _)| *path).collect();
        plan.extend(module::current(root, &paths, &cruds)?);
    }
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
        ("GET", "", "index", "index"),
        ("GET", "/create", "create", "create"),
        ("POST", "", "store", "create"),
        ("GET", "/{id}", "show", "show"),
        ("GET", "/{id}/edit", "edit", "edit"),
        ("PUT", "/{id}/edit", "update", "edit"),
    ];
    /// A single entity's: its row's page and its form, at its own path.
    const SINGLE: [(&str, &str, &str, &str); 3] = [
        ("GET", "", "show", "show"),
        ("GET", "/edit", "edit", "edit"),
        ("PUT", "/edit", "update", "edit"),
    ];
    let mut out = Vec::new();
    for (_, spec) in cruds {
        let table = &spec.table;
        let roles = |reads: bool| {
            spec.access.as_ref().map_or_else(Vec::new, |shared| {
                let access = if reads { &shared.read } else { &shared.write };
                access.roles().to_vec()
            })
        };
        let routes: &[(&str, &str, &str, &str)] = if spec.single { &SINGLE } else { &ROUTES };
        // A crud with no form for a new row serves neither of its routes.
        let routes = routes
            .iter()
            .filter(|(.., page)| spec.create || *page != "create");
        out.extend(routes.map(|&(method, rest, function, page)| Served {
            method,
            uri: format!("/{table}{rest}"),
            handler: format!("{table}::{function}"),
            roles: roles(matches!(function, "index" | "show")),
            page: Some(format!("{table}/{page}")),
            action: None,
            files: None,
            feed: None,
            choices: None,
        }));
        let file = spec.file();
        // A reference that searches answers its choices to who may write a row, for its form.
        let finding = spec
            .fields
            .iter()
            .filter(|(_, field)| field.searches() && field.to.as_deref() != Some(USER));
        out.extend(finding.map(|(name, _)| Served {
            method: "GET",
            uri: format!("/{table}/choices/{name}"),
            handler: format!("{file}::{name}_choices"),
            roles: roles(false),
            page: Some(format!("{table}/edit")),
            action: None,
            files: None,
            feed: None,
            choices: Some(name.clone()),
        }));
        // A field's files are given back, added and removed from the row's page.
        let holding = spec
            .fields
            .iter()
            .filter(|(_, field)| entity::is_files(field.ty));
        for (name, _) in holding {
            let routes = [
                (
                    "GET",
                    format!("/{{id}}/{name}/{{name}}"),
                    format!("{name}_file"),
                ),
                ("POST", format!("/{{id}}/{name}"), format!("add_{name}")),
                (
                    "DELETE",
                    format!("/{{id}}/{name}/{{name}}"),
                    format!("remove_{name}"),
                ),
            ];
            out.extend(routes.map(|(method, rest, function)| Served {
                method,
                uri: format!("/{table}{rest}"),
                handler: format!("{file}::{function}"),
                roles: roles(method == "GET"),
                page: Some(format!("{table}/show")),
                action: None,
                files: Some(name.clone()),
                feed: None,
                choices: None,
            }));
        }
    }
    out
}

/// What `regenerate` writes for the cruds: the whole plan of every entity
/// that has one, and nothing in an app that never had one.
///
/// # Errors
///
/// [`Error::Specs`] when an entity that has a crud can no longer have one.
pub(crate) fn current(root: &Path, entities: &[Listed<'_>]) -> Result<Cruds, Error> {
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
            let emptied = half(root, &recipe, &Library::default(), within, &[], entities)?;
            out.plan.extend(emptied.plan);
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
    checks: &[part::Check],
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
        if name == SEEN {
            out.push(format!(
                "{path}: field `{SEEN}` has the name the edit form posts the marks of what it \
                 opened with under"
            ));
        }
        let reason = match field.ty {
            Type::Json => "a form has no control for one",
            Type::File | Type::Files if module::of(path).is_some() => {
                "a module's crud keeps no file"
            }
            Type::Reference
                if Some(name.as_str()) != owner && reference(name, field, all).is_none() =>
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
            | Type::Time
            | Type::Datetime
            | Type::Enum
            | Type::Reference
            | Type::File
            | Type::Files => continue,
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
    let mut out: Vec<String> = named.flatten().collect();
    let members = spec.fields.iter().filter(|(name, field)| {
        field.ty == Type::Reference
            && field.to.as_deref() == Some(USER)
            && spec.owner.as_ref() != Some(name)
    });
    for (name, field) in members {
        if field.searches() {
            out.push(format!(
                "field `{name}` refers to a member of the staff, whom its control offers alone, \
                 and `search` is for another entity's rows"
            ));
        }
        if roles.is_empty() {
            out.push(format!(
                "field `{name}` refers to a member of the staff, a user with a role, and the app \
                 has no role: `ignibyte make:role` makes one"
            ));
        }
        if module::of(path).is_some() {
            out.push(format!(
                "field `{name}` refers to a user, and a module knows a user as its rows' owner \
                 alone"
            ));
        }
    }
    out.into_iter()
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
) -> Result<Cruds, Error> {
    if with.is_empty() {
        return Ok(Cruds::default());
    }
    let library = library::shelf(root)?;
    let roles = role::names(root)?;
    let checks = part::checks(root)?;
    let mut refused: Vec<String> = with
        .iter()
        .flat_map(|(path, spec)| problems(path, spec, all, &roles, &checks))
        .collect();
    for (path, spec) in with {
        refused.extend(unlisted(root, path, spec, with, all));
    }
    if !refused.is_empty() {
        return Err(Error::Specs(refused));
    }
    let mut out = Cruds {
        links: with
            .iter()
            .filter(|(_, spec)| spec.nav)
            .map(|(path, spec)| link(path, spec))
            .collect(),
        ..Cruds::default()
    };
    for side in with.chunk_by(|(left, _), (right, _)| module::of(left) == module::of(right)) {
        let within = side.first().and_then(|(path, _)| module::of(path));
        let half = half(root, recipe, &library, within, side, all)?;
        out.plan.extend(half.plan);
        out.framed.extend(half.framed);
    }
    Ok(out)
}

/// The link in the nav to the list of the entity at `path`.
fn link(path: &str, spec: &Spec) -> Link {
    Link {
        label: rules::sentence(&spec.table),
        href: format!("/{}", spec.table),
        icon: spec.icon.clone(),
        group: spec
            .group
            .clone()
            .or_else(|| module::of(path).map(rules::sentence)),
        access: spec.readers().clone(),
    }
}

/// The pages of `crud`, four or a single entity's two, of the app or of the module `within`: each one's
/// spec, and the template it composes.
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
) -> Result<Cruds, Error> {
    /// Each page, and what follows the table in its route.
    const PAGES: [(&str, &str); 4] = [
        ("index", ""),
        ("show", "/{id}"),
        ("create", "/create"),
        ("edit", "/{id}/edit"),
    ];
    /// A single entity's pages: its row's and its form.
    const SINGLE: [(&str, &str); 2] = [("show", ""), ("edit", "/edit")];
    let mut out = Cruds::default();
    let pages: &[(&str, &str)] = if crud.shared == Some(Rows::One) {
        &SINGLE
    } else {
        &PAGES
    };
    let pages = pages
        .iter()
        .filter(|(name, _)| crud.creates.is_some() || *name != "create");
    for &(name, rest) in pages {
        let names = [("file", crud.file.as_str()), ("table", crud.table.as_str())];
        let mut spec = outputs::rendered(
            recipe,
            recipe.output(&format!("{name}-spec"))?,
            &names,
            crud,
        )?;
        // A page names its spec's path, and the spec of a module's is in it.
        spec.path = module::place(within, &spec.path);
        let target = Target {
            command: "ignibyte make:crud",
            recipe: &recipe.id,
            path: render::path(
                recipe,
                &recipe.output(&format!("{name}-page"))?.path,
                &names,
            )?,
            route: Some(&format!("/{}{rest}", crud.table)),
        };
        let made = compose::fixed(root, &spec, target, library)?;
        out.framed.extend(made.layout.map(|layout| Framed {
            view: format!("pages.{}.{name}", crud.table),
            layout,
            path: None,
            home: None,
        }));
        out.plan.extend([spec, made.planned]);
    }
    Ok(out)
}

/// [`plan`], for the entities `with` of the app or of the module `within`. A
/// module's provider calls its cruds' routes, so the wires are the app's alone.
fn half(
    root: &Path,
    recipe: &Recipe,
    library: &Library,
    within: Option<&str>,
    with: &[Listed<'_>],
    all: &[Listed<'_>],
) -> Result<Cruds, Error> {
    let acted = action::tables(root, all)?;
    let off = page::has_members(root)?.then_some(members::OFF);
    let cruds: Vec<Crud> = with
        .iter()
        .filter_map(|(path, spec)| crud(path, spec, all))
        .map(|crud| Crud {
            offers: acted
                .contains(&crud.table)
                .then(|| format!("on_{}", crud.table)),
            off: off.filter(|_| crud.chosen.iter().any(|reference| reference.members)),
            ..crud
        })
        .collect();
    let mut out = Vec::new();
    let mut composed = Cruds::default();
    // rustfmt sorts a run of `mod` lines, so they are written in its order.
    let mut tables: Vec<&str> = Vec::new();
    for crud in &cruds {
        let names = [("file", crud.file.as_str()), ("table", crud.table.as_str())];
        for id in [MARK, "handlers"] {
            out.push(outputs::rendered(recipe, recipe.output(id)?, &names, crud)?);
        }
        let pages = pages(root, recipe, library, within, crud)?;
        composed.plan.extend(pages.plan);
        composed.framed.extend(pages.framed);
        tables.push(&crud.table);
    }
    tables.sort_unstable();
    let modules: String = tables
        .iter()
        .map(|table| format!("pub mod {table};\n"))
        .collect();
    for id in SHARED {
        out.push(outputs::planned(recipe, recipe.output(id)?)?);
    }
    let files = cruds.iter().any(|crud| !crud.holding.is_empty());
    if files {
        out.push(outputs::planned(recipe, recipe.output("files")?)?);
    }
    out.push(outputs::rendered(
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
            files,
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
    out.append(&mut composed.plan);
    if within.is_none() {
        for id in ["module-wire", "routes-wire"] {
            out.push(outputs::planned(recipe, recipe.output(id)?)?);
        }
    }
    Ok(Cruds {
        plan: out,
        ..composed
    })
}

/// The reference `name` of an entity, which is `field`; none for a field
/// that is no reference to one of `all`.
pub(crate) fn reference(name: &str, field: &Field, all: &[Listed<'_>]) -> Option<Reference> {
    let to = field.to.as_deref()?;
    let (model, shows, owner, members) = match named(to, all) {
        Some((spec, shows)) => (
            spec.name.clone(),
            shows,
            spec.owner.as_ref().map(|owner| format!("{owner}_id")),
            false,
        ),
        // A user is no entity of the app's: they are named by their name, and
        // a member of its staff is one with a role.
        None if to == USER && !all.iter().any(|(_, spec)| spec.name == USER) => {
            (USER.to_owned(), MEMBER_NAME, None, true)
        }
        None => return None,
    };
    Some(Reference {
        relation: name.to_owned(),
        column: field.column(name),
        model,
        shows: shows.to_owned(),
        owner,
        optional: field.optional,
        posted: field.is_posted(),
        lower: name.replace('_', " "),
        named: if field.optional {
            format!("json!(row.{name}.as_ref().map(|named| json!({{ {shows:?}: named.{shows} }})))")
        } else {
            format!("json!({{ {shows:?}: row.{name}.{shows} }})")
        },
        members,
        found: (field.searches() && !members).then(|| format!("choices/{name}")),
    })
}

/// The references of `references` that a form posts: those it offers whole, and
/// those whose control searches.
fn on_form(references: &[Reference]) -> (Vec<Reference>, Vec<Reference>) {
    references
        .iter()
        .filter(|one| one.posted)
        .cloned()
        .partition(|one| one.found.is_none())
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
    uses.extend(list.uses());
    let (offered, finds) = on_form(&references);
    uses.extend((!finds.is_empty()).then(|| "use laravel::http::{Json, Query};".to_owned()));
    let holding: Vec<Holding> = spec
        .fields
        .iter()
        .filter_map(|(name, field)| Holding::of(name, field))
        .collect();
    if !holding.is_empty() {
        uses.extend(HOLDING.map(str::to_owned));
    }
    let has_json = uses.iter().any(|line| line == JSON);
    if !list.private.is_empty() && !has_json {
        uses.push("use serde_json::Value;".to_owned());
    }
    models.extend(list.models());
    let guarded = spec.guards.iter();
    models.extend(guarded.map(|guard| entity::enum_name(spec, &guard.field)));
    models.extend(listings(spec, all).into_iter().map(|one| one.model));
    let [reads, writes, deletes] = roles(spec);
    uses.sort();
    uses.dedup();
    // A reference the app sets is on no form, so its model is never named.
    let chosen = references.iter().filter(|reference| reference.posted);
    models.extend(chosen.map(|reference| reference.model.clone()));
    let file = spec.file();
    let lower = file.replace('_', " ");
    let lower_list = spec.table.replace('_', " ");
    Some(Crud {
        spec: path.to_owned(),
        name: spec.name.clone(),
        creates: (spec.create && !spec.single).then(|| format!("/{}/create", spec.table)),
        heading: rules::sentence(&lower_list),
        one: rules::sentence(&lower),
        lower,
        lower_list,
        shared: spec
            .access
            .as_ref()
            .map(|_| if spec.single { Rows::One } else { Rows::Many }),
        reads,
        writes,
        deletes,
        owner: format!("{relation}_id"),
        undeleted: guards(spec, Write::Delete),
        unedited: guards(spec, Write::Edit),
        offers: None,
        written: holding.iter().any(|one| one.write.is_some()),
        holding,
        referred: listings(spec, all),
        off: None,
        uniques: uniques(spec, &relation),
        relation,
        uses,
        module: within,
        models: braced(models),
        list,
        asked: "Search",
        user: if within { "Owner" } else { USER },
        units: fields.iter().any(Input::is_number),
        fields,
        chosen: offered,
        finds,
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
pub(crate) fn uniques(spec: &Spec, owner: &str) -> Vec<Unique> {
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

/// The rule of a time of day, which the shell writes in `src/page/fields.rs`.
const TIME_OF_DAY: &str = "crate::page::fields::TimeOfDay";

/// What a form says of a text its field's type cannot read as a time: what
/// [`TIME_OF_DAY`] says of the others.
const NO_TIME: &str = "The :attribute field must be a time of day, such as 09:30.";

/// The `use` line the Rust type of a form's field of type `ty` needs.
pub(crate) const fn used(ty: Type) -> Option<&'static str> {
    match ty {
        Type::Decimal => Some("use laravel::numeric::Decimal;"),
        Type::Date => Some("use laravel::time::civil::Date;"),
        Type::Time => Some("use laravel::time::civil::Time;"),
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
    let base = match field.ty {
        Type::String => {
            let max = field.longest();
            rules.push(format!("max_length({max})"));
            rules.push(NO_NUL.to_owned());
            "String".to_owned()
        }
        Type::Text => {
            rules.push(format!("max_length({TEXT_MAX})"));
            rules.push(NO_NUL.to_owned());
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
        Type::Time => {
            // The rule is not asked of what the type cannot read, and `invalid` is said of
            // that alone: each says the same.
            rules.push(TIME_OF_DAY.to_owned());
            rules.push(format!("invalid = {}", entity::quote(NO_TIME)));
            "Time".to_owned()
        }
        Type::Enum => entity::enum_name(spec, name),
        // The type reads a moment with its offset, and refuses any other.
        Type::Datetime => "Timestamp".to_owned(),
        Type::Reference => {
            if field.label.is_none() {
                rules.push(format!("label = \"{}\"", name.replace('_', " ")));
            }
            if field.searches() {
                // What is typed, the row's name and its id, which `store` reads.
                rules.push(format!("max_length({FOUND_MAX})"));
                rules.push(NO_NUL.to_owned());
                "String".to_owned()
            } else {
                "u64".to_owned()
            }
        }
        // `problems` refuses a json before a plan is made, and no form posts a file.
        Type::Json | Type::File | Type::Files => "serde_json::Value".to_owned(),
    };
    rules.extend(field.rules());
    if let Some(label) = &field.label {
        rules.push(format!("label = \"{label}\""));
    }
    let attributes = attributes(field, answered, &rules);
    let column = field.column(name);
    let shows = reference.map_or("", |reference| reference.shows.as_str());
    Input {
        constant: column.to_uppercase(),
        said: said(
            spec,
            name,
            field,
            required,
            &field.kind(name, shows, &spec.table),
        ),
        name: column,
        ty: field.ty.name(),
        required,
        posted: field.is_posted(),
        held: match (field.optional, field.searches()) {
            (true, true) => "Option<u64>".to_owned(),
            (false, true) => "u64".to_owned(),
            (true, false) => format!("Option<{base}>"),
            (false, false) => base.clone(),
        },
        rust: if field.optional && !answered {
            format!("Option<{base}>")
        } else {
            base
        },
        attributes,
    }
}

/// The attributes above the input's field of `field`, which holds `rules`: what is
/// `answered` when left out is false.
fn attributes(field: &Field, answered: bool, rules: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    // What a reference that searches is posted is read by `store`, not filled in.
    if field.searches() {
        out.push("#[fill(skip)]".to_owned());
    }
    if field.lower {
        out.push("#[transform(lowercase)]".to_owned());
    }
    if answered {
        out.push("#[serde(default)]".to_owned());
    }
    if !rules.is_empty() {
        out.push(format!("#[validate({})]", rules.join(", ")));
    }
    out
}

/// The field `name` of `spec` as a page's `Field`, which holds a `kind`: the Rust of its
/// constant.
fn said(spec: &Spec, name: &str, field: &Field, required: bool, kind: &str) -> String {
    let new = format!(
        "Field::new({}, {}, {kind})",
        entity::quote(&field.column(name)),
        entity::quote(&field.called(name))
    );
    let default = match &field.default {
        Some(toml::Value::String(text)) => Some(text.clone()),
        Some(toml::Value::Integer(number)) => Some(number.to_string()),
        Some(toml::Value::Boolean(flag)) => Some(flag.to_string()),
        _ => None,
    };
    let mut more = Vec::new();
    if required {
        more.push("is_required: true".to_owned());
    }
    let needed = field.required_if.as_ref().map(|when| when.said(spec));
    more.extend(needed.map(|text| format!("help: {}", entity::quote(&text))));
    if !field.is_posted() {
        more.push("is_posted: false".to_owned());
    }
    more.extend(default.map(|text| format!("default: {}", entity::quote(&text))));
    if more.is_empty() {
        new
    } else {
        format!("Field {{ {}, ..{new} }}", more.join(", "))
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

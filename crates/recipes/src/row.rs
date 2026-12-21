//! A page about one row, named in its path: `/cars/{vehicle:slug}` is the row of
//! `Vehicle` whose `slug` is the segment, and `/tasks/{task}/sheet` the `Task`
//! whose id it is. The row is found and shown by `src/rows/<page>.rs`,
//! generated: to a signed-in user as the entity's crud shows it, and to anyone
//! the fields its `[public]` names, of the rows it keeps to. A page for a
//! signed-in user may say what it shows instead, `shows`: then it reads the row
//! itself, and needs no crud. A row there is not, or that is not the reader's,
//! is 404.

use serde::{Deserialize, Serialize};

use crate::crud::Listed;
use crate::entity::{self, Field, Spec, Type};
use crate::module;
use crate::role::Access;
use crate::rules;

/// The model of the app's users, whom a reference may name.
const USER: &str = "User";

/// The one field of a user a row's page shows.
const USER_NAME: &str = "name";

/// The parameter of a page's path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Parameter {
    /// The entity, in snake case: `vehicle`.
    pub(crate) entity: String,
    /// The field the row is found by; its id when none.
    pub(crate) field: Option<String>,
}

impl Parameter {
    /// The parameter of `path`, when one of its segments is one.
    pub(crate) fn of(path: &str) -> Option<Self> {
        path.split('/').find_map(Self::segment)
    }

    /// The parameter `segment` is, when it is `{entity}` or `{entity:field}`.
    pub(crate) fn segment(segment: &str) -> Option<Self> {
        let inner = segment.strip_prefix('{')?.strip_suffix('}')?;
        let (entity, field) = match inner.split_once(':') {
            Some((entity, field)) => (entity, Some(field)),
            None => (inner, None),
        };
        let named = |text: &str| {
            text.starts_with(|c: char| c.is_ascii_lowercase())
                && text
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        };
        (named(entity) && field.is_none_or(named)).then(|| Self {
            entity: entity.to_owned(),
            field: field.map(str::to_owned),
        })
    }

    /// Its name in the route: `id`, or the field's.
    fn key(&self) -> &str {
        self.field.as_deref().unwrap_or("id")
    }
}

/// `path` as its route has it: the parameter named by what it holds,
/// `/cars/{slug}`, so that it stands beside a crud's `/{table}/{id}`.
pub(crate) fn route(path: &str) -> String {
    let segments: Vec<String> = path
        .split('/')
        .map(|segment| {
            Parameter::segment(segment)
                .map_or_else(|| segment.to_owned(), |one| format!("{{{}}}", one.key()))
        })
        .collect();
    segments.join("/")
}

/// The entity of `all` that `parameter` names.
fn entity<'specs>(parameter: &Parameter, all: &[Listed<'specs>]) -> Option<Listed<'specs>> {
    all.iter()
        .find(|(_, spec)| rules::snake(&spec.name) == parameter.entity)
        .copied()
}

/// Why the page at `path` for `access`, in the layout `layout`, cannot be about
/// the row its parameter names, one line each; nothing for a page with none.
/// `all` are the app's entities, and `cruds` those with a crud.
pub(crate) fn problems(
    path: &str,
    access: &Access,
    layout: Option<&str>,
    shows: &[Show],
    all: &[Listed<'_>],
    cruds: &[String],
) -> Vec<String> {
    let Some(parameter) = Parameter::of(path) else {
        return Vec::new();
    };
    let name = &parameter.entity;
    let Some((at, spec)) = entity(&parameter, all) else {
        return vec![format!(
            "the path's `{{{name}}}` names no entity of the app's; it is the entity's name in \
             snake case, as `{{vehicle}}` for `Vehicle`"
        )];
    };
    let mut out = Vec::new();
    if let Some(module) = module::of(at) {
        out.push(format!(
            "`{}` is the module `{module}`'s, and a module's tables are its own",
            spec.name
        ));
    }
    if shows.is_empty() && !cruds.contains(&spec.name) {
        out.push(format!(
            "`{}` has no crud, whose fields a row's page shows; say which it shows, `--show \
             <field>`, or `ignibyte make:crud {}` makes the crud",
            spec.name, spec.name
        ));
    }
    out.extend(unshown(spec, shows, access, all));
    if let Some(field) = &parameter.field {
        out.extend(unkeyed(spec, field));
    }
    out.extend(placed(path, &parameter, spec));
    out.extend(readers(spec, access, layout));
    out
}

/// The names a row page's `called` puts in braces, in order: `year`, `make` of
/// `{year} {make}`; none when a brace is not closed.
pub(crate) fn names(called: &str) -> Option<Vec<&str>> {
    let mut out = Vec::new();
    let mut rest = called;
    while let Some((_, after)) = rest.split_once('{') {
        let (name, then) = after.split_once('}')?;
        out.push(name);
        rest = then;
    }
    (!rest.contains('}')).then_some(out)
}

/// Why `called`, what the row of the page at `path` for `access` is called, is
/// refused, one line each: it names a field the page does not show to each of
/// its readers, as `shows` says or else its crud or the entity's `[public]`.
pub(crate) fn uncalled(
    called: &str,
    path: &str,
    access: &Access,
    shows: &[Show],
    all: &[Listed<'_>],
) -> Vec<String> {
    let Some(parameter) = Parameter::of(path) else {
        return vec![
            "`called` says what the row of a page is called, and the page's path names no row"
                .to_owned(),
        ];
    };
    let Some((_, spec)) = entity(&parameter, all) else {
        return Vec::new();
    };
    let Some(named) = names(called).filter(|named| !named.is_empty()) else {
        return vec![format!(
            "`called` is `{called}`: it names each field of the row in braces, as `{{year}} \
             {{make}}`"
        )];
    };
    let visible: Vec<String> = if !shows.is_empty() {
        shows.iter().map(|show| show.field().to_owned()).collect()
    } else if *access == Access::Anyone {
        spec.public
            .as_ref()
            .map(|public| public.fields.clone())
            .unwrap_or_default()
    } else {
        spec.fields
            .iter()
            .filter(|(_, field)| field.read.is_none())
            .map(|(name, _)| name.clone())
            .collect()
    };
    let is_text = |name: &str| {
        let first = name.split('.').next().unwrap_or(name);
        spec.field(first)
            .is_none_or(|field| !entity::is_files(field.ty))
    };
    named
        .into_iter()
        .filter(|name| !(visible.iter().any(|one| one == name) && is_text(name)))
        .map(|name| {
            format!(
                "`called` names `{{{name}}}`, which is not a field the page shows each of its \
                 readers as text"
            )
        })
        .collect()
}

/// Why the field `name` of `spec` finds no one row.
fn unkeyed(spec: &Spec, name: &str) -> Option<String> {
    let unique = spec
        .indexes
        .iter()
        .any(|index| index.unique && index.fields == [name]);
    // A counter has a unique index of its own, which the spec does not list.
    let keys = spec.field(name).is_some_and(|field| {
        field.ty == Type::String
            && !field.optional
            && field.read.is_none()
            && (unique || field.counter.is_some())
    });
    (!keys).then(|| {
        format!(
            "a row is found by `{name}`, which is no required `string` of `{}` with a unique \
             index of its own, or a counter, that everyone who reads it sees",
            spec.name
        )
    })
}

/// Why `path` cannot stand where it is: under the entity's own table, a page is
/// `/<table>/{<entity>}/<segment>`, by the row's id.
fn placed(path: &str, parameter: &Parameter, spec: &Spec) -> Option<String> {
    let segments: Vec<&str> = path.split('/').skip(1).collect();
    if segments.first() != Some(&spec.table.as_str()) {
        return None;
    }
    let fits = segments.len() == 3
        && parameter.field.is_none()
        && segments
            .get(1)
            .is_some_and(|one| Parameter::segment(one).is_some())
        && segments
            .get(2)
            .is_some_and(|last| !["edit", "create"].contains(last));
    (!fits).then(|| {
        format!(
            "the path `{path}` is under `/{}`, the crud's: there a row's page is `/{}/{{{}}}/<word>`, \
             by its id, and the word is not `edit`",
            spec.table, spec.table, parameter.entity
        )
    })
}

/// Why who opens the page may not see the row of `spec`, or would see what is
/// not theirs in the layout `layout`.
fn readers(spec: &Spec, access: &Access, layout: Option<&str>) -> Vec<String> {
    let name = &spec.name;
    let mut out = Vec::new();
    if *access != Access::Anyone {
        if spec.owner.is_none() && spec.access.is_none() {
            out.push(format!(
                "`{name}` has no `owner` and no `[access]`, so no one is its reader; give it one"
            ));
        }
        if let Some(shared) = spec.access.as_ref()
            && !access.is_within(&shared.read)
        {
            out.push(format!(
                "`access` is {access}, and who may read `{name}` is {}: the page would show its \
                 rows to others",
                shared.read
            ));
        }
        return out;
    }
    if spec.public.is_none() {
        out.push(format!(
            "`access` is \"anyone\", and `{name}` has no `[public]` to say what of a row anyone \
             may see"
        ));
    }
    if !matches!(layout, Some("Public" | "Print")) {
        out.push(
            "`access` is \"anyone\", and a row's page for anyone stands in the layout `Public` or \
             `Print`, which show nothing of a signed-in user's"
                .to_owned(),
        );
    }
    out
}

/// What the half and the handler of a row's page are given.
#[derive(Debug, Serialize)]
pub(crate) struct View {
    /// The model: `Vehicle`.
    model: String,
    /// The crud's module: `vehicle`.
    crud: String,
    /// The field the row is found by, when not its id.
    field: Option<String>,
    /// The Rust type of the key: `u64` or `String`.
    key: &'static str,
    /// Whether the page is for a signed-in user, who sees the row as the crud
    /// shows it.
    signed: bool,
    /// The fields anyone may see, as the items of a Rust slice.
    seen: String,
    /// The filter that keeps the rows anyone may see, as Rust.
    filter: Option<String>,
    /// The enum that filter names.
    kind: Option<String>,
    /// What the page shows when it says so itself, rather than the crud.
    own: Option<Own>,
    /// The fields of files anyone may see, given back under the page.
    pub(crate) files: Vec<String>,
    /// The entity's table, whose folder keeps its files.
    table: String,
    /// The page's path before its parameter: `/cars/` of `/cars/{vehicle}`.
    before: String,
    /// What offers the actions for anyone on the row, a function of
    /// `src/actions/`: `on_public_vehicles`; none when there is none.
    pub(crate) offers: Option<String>,
    /// The page's path after its parameter: `/sheet` of `/tasks/{task}/sheet`.
    after: String,
    /// What the row is called, as a Rust string, when its page's spec says.
    called: Option<String>,
}

impl View {
    /// It for a page whose spec says the row is `called` so.
    pub(crate) fn called(self, called: Option<&str>) -> Self {
        Self {
            called: called.map(entity::quote),
            ..self
        }
    }
}

/// What a page that says what it shows reads, and how it calls each field.
#[derive(Debug, Serialize)]
pub(crate) struct Own {
    /// Each field, as the Rust of a `Field`.
    fields: Vec<String>,
    /// The fields of the row itself.
    names: Vec<String>,
    /// The owner's column, when the entity has one: `owner_id`.
    owner: Option<String>,
    /// Each row it refers to that it shows a field of.
    joins: Vec<Join>,
    /// The models it reads, for its `use`.
    models: String,
    /// Whether a field is a number with a unit.
    units: bool,
    /// Whether it reads who asked: for an owner, its own or a referred row's.
    asks: bool,
}

/// A row the page's row refers to, of which it shows fields.
#[derive(Debug, Serialize)]
pub(crate) struct Join {
    /// The reference: `customer`, and the key of its fields: `customer.name`.
    relation: String,
    /// Its model: `Customer`.
    model: String,
    /// The column that holds its id: `customer_id`.
    column: String,
    /// Whether the reference may be empty.
    optional: bool,
    /// Its owner's column, when it has one.
    owner: Option<String>,
    /// The fields shown of it.
    names: Vec<String>,
}

/// A field a row's page shows: of the row, `price`, or of a row it refers to,
/// `vehicle.make`, under its own label or the one the page gives it.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(untagged)]
pub(crate) enum Show {
    /// The field, under its label.
    Named(String),
    /// The field under the page's label.
    Called {
        /// The field: `price` or `vehicle.make`.
        field: String,
        /// What the page calls it.
        label: String,
    },
}

impl Show {
    /// What `--show` gives: `price`, or `price=Price paid` with its label.
    pub(crate) fn parse(text: &str) -> Self {
        match text.split_once('=') {
            Some((field, label)) => Self::Called {
                field: field.trim().to_owned(),
                label: label.trim().to_owned(),
            },
            None => Self::Named(text.trim().to_owned()),
        }
    }

    /// The field it names.
    pub(crate) fn field(&self) -> &str {
        match self {
            Self::Named(field) | Self::Called { field, .. } => field,
        }
    }

    /// The label the page gives it, when it gives one.
    fn label(&self) -> Option<&str> {
        match self {
            Self::Named(_) => None,
            Self::Called { label, .. } => Some(label),
        }
    }

    /// Its item in a spec's `shows`.
    fn text(&self) -> String {
        match self {
            Self::Named(field) => entity::quote(field),
            Self::Called { field, label } => format!(
                "{{ field = {}, label = {} }}",
                entity::quote(field),
                entity::quote(label)
            ),
        }
    }
}

/// The line `shows = [...]` of a spec; nothing when it shows the crud's.
pub(crate) fn shows_text(shows: &[Show]) -> String {
    if shows.is_empty() {
        return String::new();
    }
    let items: Vec<String> = shows.iter().map(Show::text).collect();
    format!("shows = [{}]\n", items.join(", "))
}

/// The field a page may show of a row, and what it says when it may not: a
/// file, `json` or a reference is no field to show here.
fn showable(field: &Field) -> Option<&'static str> {
    match field.ty {
        Type::File | Type::Files => Some("a file, which a row's own page shows"),
        Type::Json => Some("`json`, which no page shows"),
        Type::Reference => {
            Some("a reference: name a field of the row it refers to, `<reference>.<field>`")
        }
        _ => None,
    }
}

/// Why the fields `shows` names cannot be shown of a row of `spec` to who opens
/// the page, `access`, one line each.
fn unshown(spec: &Spec, shows: &[Show], access: &Access, all: &[Listed<'_>]) -> Vec<String> {
    let mut out = Vec::new();
    if shows.is_empty() {
        return out;
    }
    if *access == Access::Anyone {
        out.push(
            "`shows` is for a page a user signs in for; what anyone sees of a row is its \
             entity's `[public]`"
                .to_owned(),
        );
        return out;
    }
    let mut seen: Vec<&str> = Vec::new();
    for show in shows {
        let named = show.field();
        if seen.contains(&named) {
            out.push(format!("`shows` names `{named}` twice"));
        }
        seen.push(named);
        out.extend(unseen(spec, named, access, all));
    }
    out
}

/// Why `named`, of `spec` or of a row it refers to, cannot be shown to `access`.
fn unseen(spec: &Spec, named: &str, access: &Access, all: &[Listed<'_>]) -> Option<String> {
    let (first, rest) = match named.split_once('.') {
        Some((first, rest)) => (first, Some(rest)),
        None => (named, None),
    };
    let Some(field) = spec.field(first) else {
        return Some(format!("`{named}`: `{}` has no field `{first}`", spec.name));
    };
    if let Some(read) = &field.read
        && !access.is_within(read)
    {
        return Some(format!(
            "`{named}`: who may see `{first}` is {read}, and the page is for {access}"
        ));
    }
    let Some(rest) = rest else {
        return showable(field).map(|why| format!("`{named}` is {why}"));
    };
    if field.ty != Type::Reference {
        return Some(format!("`{named}`: `{first}` refers to no row"));
    }
    let target = field.to.as_deref().unwrap_or_default();
    if target == USER {
        return (rest != USER_NAME)
            .then(|| format!("`{named}`: of a user, a page shows their `{USER_NAME}` alone"));
    }
    let Some((_, other)) = all.iter().find(|(_, one)| one.name == target) else {
        return Some(format!("`{named}`: `{target}` is no entity of the app's"));
    };
    if let Some(shared) = &other.access
        && !access.is_within(&shared.read)
    {
        return Some(format!(
            "`{named}`: who may read `{target}` is {}, and the page is for {access}",
            shared.read
        ));
    }
    let Some(shown) = other.field(rest) else {
        return Some(format!("`{named}`: `{target}` has no field `{rest}`"));
    };
    if let Some(read) = &shown.read
        && !access.is_within(read)
    {
        return Some(format!(
            "`{named}`: who may see `{target}`'s `{rest}` is {read}, and the page is for {access}"
        ));
    }
    showable(shown).map(|why| format!("`{named}` is {why}"))
}

/// What the templates of the page at `path`, for `access`, are given; none
/// when it has no parameter. A page that `shows` its own fields reads them.
pub(crate) fn view(
    path: &str,
    access: &Access,
    shows: &[Show],
    all: &[Listed<'_>],
    offered: &[String],
) -> Option<View> {
    let parameter = Parameter::of(path)?;
    let (_, spec) = entity(&parameter, all)?;
    let public = spec.public.as_ref();
    let seen: Vec<String> = public
        .map(|one| one.fields.iter().map(|name| entity::quote(name)).collect())
        .unwrap_or_default();
    let signed = *access != Access::Anyone;
    // The files anyone may see are given back under their page, for no other
    // route is open to them.
    let files: Vec<String> = public
        .filter(|_| !signed)
        .map(|one| {
            one.fields
                .iter()
                .filter(|name| {
                    spec.field(name)
                        .is_some_and(|field| entity::is_files(field.ty))
                })
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let (before, after) = around(path);
    Some(View {
        model: spec.name.clone(),
        crud: rules::snake(&spec.name),
        field: parameter.field.clone(),
        key: if parameter.field.is_some() {
            "String"
        } else {
            "u64"
        },
        signed,
        seen: seen.join(", "),
        filter: public.and_then(|one| one.filter(spec)),
        kind: public.and_then(|one| one.kind(spec)),
        own: (!shows.is_empty()).then(|| own(spec, shows, all)),
        files,
        // An action for anyone is offered on its row's page for anyone, by id.
        offers: (!signed && parameter.field.is_none() && offered.contains(&spec.name))
            .then(|| format!("on_public_{}", spec.table)),
        table: spec.table.clone(),
        before,
        after,
        called: None,
    })
}

/// The path `path` before its parameter, and after it: `/tasks/` and `/sheet`
/// of `/tasks/{task}/sheet`.
fn around(path: &str) -> (String, String) {
    let at = path.find('{').unwrap_or(path.len());
    let (before, rest) = path.split_at_checked(at).unwrap_or((path, ""));
    let after = rest
        .find('}')
        .map_or("", |end| rest.get(end + 1..).unwrap_or_default());
    (before.to_owned(), after.to_owned())
}

/// What a page that shows `shows` of a row of `spec` reads, and how it calls
/// each field.
fn own(spec: &Spec, shows: &[Show], all: &[Listed<'_>]) -> Own {
    let mut fields = Vec::new();
    let mut columns = Vec::new();
    let mut joins: Vec<Join> = Vec::new();
    let mut models = vec![USER.to_owned(), spec.name.clone()];
    for show in shows {
        let path = show.field();
        let (first, rest) = path.split_once('.').unwrap_or((path, ""));
        let Some(field) = spec.field(first) else {
            continue;
        };
        let (kind, called) = if rest.is_empty() {
            columns.push(first.to_owned());
            (field.kind(path, "", &spec.table), field.called(first))
        } else {
            let target = field.to.clone().unwrap_or_default();
            let other = all
                .iter()
                .find(|(_, one)| one.name == target)
                .map(|(_, one)| *one);
            joined(&mut joins, first, field, other, rest);
            if !models.contains(&target) {
                models.push(target);
            }
            // Of a user, the one field shown is their name, which is text.
            let source = other.and_then(|one| one.field(rest));
            let words = source.map_or_else(|| rules::sentence(rest), |one| one.called(rest));
            let kind = source.map_or_else(
                || "Kind::Text".to_owned(),
                |one| one.kind(path, "", &spec.table),
            );
            let called = format!("{} {}", field.called(first), words.to_lowercase());
            (kind, called)
        };
        fields.push(format!(
            "Field::new({}, {}, {kind})",
            entity::quote(path),
            entity::quote(show.label().unwrap_or(&called))
        ));
    }
    let owner = owner_of(spec);
    let asks = owner.is_some() || joins.iter().any(|join| join.owner.is_some());
    models.sort();
    models.dedup();
    Own {
        units: fields.iter().any(|field| field.contains("Unit::")),
        fields,
        names: columns,
        owner,
        joins,
        models: models.join(", "),
        asks,
    }
}

/// The owner's column of `spec`'s rows, when they have one: `owner_id`.
fn owner_of(spec: &Spec) -> Option<String> {
    let name = spec.owner.as_ref()?;
    Some(spec.field(name)?.column(name))
}

/// Adds `rest`, a field of the row the reference `relation` names, to what
/// `joins` reads of that row; the row is read once however many it shows.
fn joined(joins: &mut Vec<Join>, relation: &str, field: &Field, other: Option<&Spec>, rest: &str) {
    if let Some(join) = joins.iter_mut().find(|join| join.relation == relation) {
        join.names.push(rest.to_owned());
        return;
    }
    joins.push(Join {
        relation: relation.to_owned(),
        model: field.to.clone().unwrap_or_default(),
        column: field.column(relation),
        optional: field.optional,
        owner: other.and_then(owner_of),
        names: vec![rest.to_owned()],
    });
}

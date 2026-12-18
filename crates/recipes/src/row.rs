//! A page about one row, named in its path: `/cars/{vehicle:slug}` is the row of
//! `Vehicle` whose `slug` is the segment, and `/tasks/{task}/sheet` the `Task`
//! whose id it is. The row is found and shown by `src/rows/<page>.rs`,
//! generated: to a signed-in user as the entity's crud shows it, and to anyone
//! the fields its `[public]` names, of the rows it keeps to. A row there is not,
//! or that is not the reader's, is 404.

use serde::Serialize;

use crate::crud::Listed;
use crate::entity::{self, Spec, Type};
use crate::module;
use crate::role::Access;
use crate::rules;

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
    if !cruds.contains(&spec.name) {
        out.push(format!(
            "`{}` has no crud, whose fields a row's page shows; `ignibyte make:crud {}` makes it",
            spec.name, spec.name
        ));
    }
    if let Some(field) = &parameter.field {
        out.extend(unkeyed(spec, field));
    }
    out.extend(placed(path, &parameter, spec));
    out.extend(readers(spec, access, layout));
    out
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
}

/// What the templates of the page at `path`, for `access`, are given; none
/// when it has no parameter.
pub(crate) fn view(path: &str, access: &Access, all: &[Listed<'_>]) -> Option<View> {
    let parameter = Parameter::of(path)?;
    let (_, spec) = entity(&parameter, all)?;
    let public = spec.public.as_ref();
    let seen: Vec<String> = public
        .map(|one| one.fields.iter().map(|name| entity::quote(name)).collect())
        .unwrap_or_default();
    Some(View {
        model: spec.name.clone(),
        crud: rules::snake(&spec.name),
        field: parameter.field.clone(),
        key: if parameter.field.is_some() {
            "String"
        } else {
            "u64"
        },
        signed: *access != Access::Anyone,
        seen: seen.join(", "),
        filter: public.and_then(|one| one.filter(spec)),
        kind: public.and_then(|one| one.kind(spec)),
    })
}

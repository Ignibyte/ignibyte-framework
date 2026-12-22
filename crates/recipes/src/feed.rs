//! The `feed` recipe: an entity's rows as JSON or XML for another system. Its
//! spec, in `feeds/`, names the entity, the fields, the filters, the order and
//! a path for each format. A feed is for anyone, so it gives only what the
//! entity's `[public]` lets anyone see: its rows, and of them its fields.

use std::ops::RangeInclusive;
use std::path::Path;

use serde::Deserialize;
use serde::Serialize;

use crate::catalog;
use crate::catalog::Kind;
use crate::engine;
use crate::engine::Mode;
use crate::engine::Planned;
use crate::entity;
use crate::entity::Drops;
use crate::entity::Spec;
use crate::entity::Type;
use crate::error::Error;
use crate::module;
use crate::outputs;
use crate::record;
use crate::record::Record;
use crate::render;
use crate::rules;
use crate::surface;
use crate::surface::Item;
use crate::surface::Served;

/// The folder of the specs.
const FOLDER: &str = "feeds";

/// What a spec's file name ends in.
const SUFFIX: &str = ".feed.toml";

/// The rows a page of JSON holds when the spec does not say.
const PER_PAGE: u64 = 20;

/// The rows a page of JSON may hold.
const PAGES: RangeInclusive<u64> = 1..=100;

/// The names a feed cannot have: those of the recipe's own files.
const KEPT: [&str; 2] = ["Core", "Mod"];

/// The parameter a page of JSON is asked for by, which no filter may be.
const PAGE: &str = "page";

/// The output written for a feed with XML alone.
const SCHEMA: &str = "schema";

/// A feed of the app.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Feed {
    /// The feed, in Pascal case.
    pub(crate) name: String,
    /// One line saying who reads it.
    about: String,
    /// The entity whose rows it gives.
    entity: String,
    /// The fields it gives, after the id, in their order.
    fields: Vec<String>,
    /// The fields a request may narrow its rows by, each to one value.
    #[serde(default)]
    filters: Vec<String>,
    /// The field its rows are in the order of, `:desc` for the last first;
    /// the id when left out.
    order: Option<String>,
    /// An `enum` that keeps it to some rows, more than `[public]` does.
    when: Option<String>,
    /// Its values that do.
    #[serde(default)]
    is: Vec<String>,
    /// The path of its JSON.
    json: Option<String>,
    /// The path of its XML.
    xml: Option<String>,
    /// The rows a page of its JSON holds.
    per_page: Option<u64>,
}

/// What `ignibyte make:feed` is given.
#[derive(Debug)]
pub(crate) struct Arguments<'given> {
    /// The feed, in Pascal case.
    pub(crate) name: &'given str,
    /// Who reads it.
    pub(crate) about: &'given str,
    /// `--entity`.
    pub(crate) entity: &'given str,
    /// Each `--field`.
    pub(crate) fields: Vec<String>,
    /// Each `--filter`.
    pub(crate) filters: Vec<String>,
    /// `--order`.
    pub(crate) order: Option<&'given str>,
    /// `--when`, `<field>:<value>,<value>`.
    pub(crate) when: Option<&'given str>,
    /// `--json-path`.
    pub(crate) json: Option<&'given str>,
    /// `--xml-path`.
    pub(crate) xml: Option<&'given str>,
    /// `--per-page`.
    pub(crate) per_page: Option<&'given str>,
}

/// A value of an `enum`, as the templates are given it.
#[derive(Debug, Serialize)]
struct Valued {
    /// As it is stored and asked for.
    text: String,
    /// Its variant.
    variant: String,
}

/// A filter, as the feed's template is given it.
#[derive(Debug, Serialize)]
struct Filter {
    /// The field.
    name: String,
    /// The Rust type its value is read as; an `enum`'s is matched instead.
    ty: &'static str,
    /// What it takes, said to a request that gives another.
    takes: String,
    /// An `enum`'s type.
    kind: String,
    /// An `enum`'s values.
    values: Vec<Valued>,
}

/// A field, as the schema is given it.
#[derive(Debug, Serialize)]
struct Typed {
    /// The field, which is its element's name.
    name: String,
    /// Its XML Schema type; an `enum`'s values are listed instead.
    xsd: &'static str,
    /// Whether it may have no value, when its element is left out.
    optional: bool,
    /// An `enum`'s values.
    values: Vec<Valued>,
}

/// What the templates are given of one feed.
#[derive(Debug, Serialize)]
struct View {
    /// The name: `Stock`.
    name: String,
    /// The name in snake case: `stock`.
    file: String,
    /// Who reads it.
    about: String,
    /// The spec's path.
    spec: String,
    /// The schema's path.
    schema: String,
    /// The model.
    model: String,
    /// The table, the XML's outer element.
    table: String,
    /// The entity in snake case, the element of a row.
    one: String,
    /// The `enum` types its filters and its rows' conditions name.
    kinds: Vec<String>,
    /// Its fields, as the items of a Rust slice.
    fields: String,
    /// Its fields, said.
    fields_said: String,
    /// Its filters.
    filters: Vec<Filter>,
    /// Its filters, as the items of a Rust slice.
    filters_said: String,
    /// Its filters and the page, as the same.
    paged: String,
    /// The rows a page of its JSON holds.
    per_page: u64,
    /// The conditions every row it gives meets, as Rust.
    keeps: Vec<String>,
    /// The field its rows are ordered by.
    by: String,
    /// `asc` or `desc`.
    direction: &'static str,
    /// The path of its JSON.
    json: Option<String>,
    /// The path of its XML.
    xml: Option<String>,
    /// Its own `when`.
    when: Option<String>,
    /// Its values, said.
    is_said: String,
    /// Its fields, as the schema is given them.
    typed: Vec<Typed>,
}

/// What the module that declares every feed is given.
#[derive(Debug, Serialize)]
struct Listing<'views> {
    /// The feeds, in their files' order.
    feeds: &'views [View],
}

impl Record for Feed {
    fn name(&self) -> &str {
        &self.name
    }

    fn problems(&self) -> Vec<String> {
        let mut out = record::named("feed", &self.name, &self.about);
        if KEPT.contains(&self.name.as_str()) || rules::is_keyword(&rules::snake(&self.name)) {
            out.push(format!(
                "`{}` names a file that is not the feed's",
                self.name
            ));
        }
        if self.fields.is_empty() {
            out.push(
                "`fields` names none: a feed gives the fields it names, and no other".to_owned(),
            );
        }
        out.extend(twice("fields", &self.fields));
        out.extend(twice("filters", &self.filters));
        for filter in &self.filters {
            if filter == PAGE {
                out.push(format!(
                    "`filters` names `{PAGE}`, which asks for a page of the JSON"
                ));
            } else if !self.fields.contains(filter) {
                out.push(format!(
                    "`filters` names `{filter}`, which is not in `fields`: a feed is narrowed by \
                     what it gives alone"
                ));
            }
        }
        out.extend(self.unformatted());
        if self.when.is_none() && !self.is.is_empty() {
            out.push("`is` is given, and no `when` for it to be of".to_owned());
        }
        out
    }
}

impl Feed {
    /// What of its formats and paths is refused, one line each.
    fn unformatted(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.json.is_none() && self.xml.is_none() {
            out.push("it has neither `json` nor `xml`, a path for each format it is in".to_owned());
        }
        for (format, path) in [("json", &self.json), ("xml", &self.xml)] {
            let Some(path) = path else { continue };
            if !is_path(path) {
                out.push(format!(
                    "`{format} = \"{path}\"` is no path: `/` and segments of lowercase letters, \
                     digits, `-`, `_` and `.`, as `/feeds/vehicles.xml`"
                ));
            }
        }
        if self.json.is_some() && self.json == self.xml {
            out.push("`json` and `xml` are the same path".to_owned());
        }
        match (self.per_page, &self.json) {
            (Some(_), None) => {
                out.push("`per_page` is for a feed with `json`; its XML is every row".to_owned());
            }
            (Some(per_page), Some(_)) if !PAGES.contains(&per_page) => out.push(format!(
                "`per_page = {per_page}` is not {} to {}",
                PAGES.start(),
                PAGES.end()
            )),
            _ => {}
        }
        out
    }

    /// The field it is ordered by, and whether the last comes first.
    fn ordered(&self) -> (&str, bool) {
        match self.order.as_deref() {
            None => ("id", false),
            Some(order) => order
                .strip_suffix(":desc")
                .map_or((order, false), |field| (field, true)),
        }
    }

    /// The paths it answers at: its JSON, a row of it, and its XML.
    fn paths(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(json) = &self.json {
            out.push(json.clone());
            out.push(format!("{json}/{{id}}"));
        }
        out.extend(self.xml.clone());
        out
    }

    /// Why it cannot be of the entity `spec`, whose spec is at `of`, one line
    /// each.
    fn misfit(&self, spec: &Spec, of: &str) -> Vec<String> {
        let mut out = Vec::new();
        if module::of(of).is_some() {
            out.push(format!(
                "`{}` is a module's, whose rows no feed gives",
                spec.name
            ));
        }
        if spec.owner.is_some() {
            out.push(format!(
                "`{}` has an `owner`: a row that is a user's own is no one else's, and a feed \
                 gives rows to anyone",
                spec.name
            ));
        }
        let Some(public) = &spec.public else {
            out.push(format!(
                "`{}` has no `[public]`, which says what anyone may see of it; a feed gives no \
                 more",
                spec.name
            ));
            return out;
        };
        for name in &self.fields {
            if !public.fields.contains(name) {
                out.push(format!(
                    "`fields` names `{name}`, which is not in `{}`'s `[public]`, so not anyone's \
                     to see",
                    spec.name
                ));
            } else if spec
                .field(name)
                .is_some_and(|field| entity::is_files(field.ty))
            {
                out.push(format!(
                    "`fields` names `{name}`, which keeps files: a feed gives no file, which a \
                     row's page for anyone shows"
                ));
            }
        }
        for name in &self.filters {
            let ty = spec.field(name).map(|field| field.ty);
            if !matches!(
                ty,
                Some(Type::String | Type::Int | Type::Bigint | Type::Bool | Type::Enum)
            ) {
                out.push(format!(
                    "`filters` names `{name}`, and a filter is a `string`, a number, a `bool` or \
                     an `enum`, given one value"
                ));
            }
        }
        let (by, _) = self.ordered();
        if by != "id" && !self.fields.iter().any(|name| name == by) {
            out.push(format!("`order` is by `{by}`, which is not in `fields`"));
        }
        if let Some(name) = &self.when {
            out.extend(kept(spec, name, &self.is));
        }
        out
    }

    /// The spec's text, as `make:feed` writes it.
    fn text(&self) -> String {
        let mut out = format!(
            "name = {}\nabout = {}\nentity = {}\n{}{}",
            entity::quote(&self.name),
            entity::quote(&self.about),
            entity::quote(&self.entity),
            entity::array("fields", &self.fields),
            entity::array("filters", &self.filters),
        );
        let pairs = [
            ("order", &self.order),
            ("when", &self.when),
            ("json", &self.json),
            ("xml", &self.xml),
        ];
        for (key, value) in pairs {
            let Some(value) = value else { continue };
            out.push_str(&format!("{key} = {}\n", entity::quote(value)));
            if key == "when" {
                out.push_str(&entity::array("is", &self.is));
            }
        }
        if let Some(per_page) = self.per_page {
            out.push_str(&format!("per_page = {per_page}\n"));
        }
        out
    }

    /// What the templates are given, when its spec is at `path` and its
    /// entity is `spec`.
    fn view(&self, path: &str, spec: &Spec) -> View {
        let file = rules::snake(&self.name);
        let slice = |of: &[&str]| {
            of.iter()
                .map(|one| entity::quote(one))
                .collect::<Vec<String>>()
                .join(", ")
        };
        let fields: Vec<&str> = self.fields.iter().map(String::as_str).collect();
        let filters: Vec<&str> = self.filters.iter().map(String::as_str).collect();
        let mut paged = filters.clone();
        paged.push(PAGE);
        let (by, descending) = self.ordered();
        let mut keeps = Vec::new();
        let mut kinds = Vec::new();
        if let Some(public) = &spec.public {
            keeps.extend(public.filter(spec));
            kinds.extend(public.kind(spec));
        }
        if let Some(name) = &self.when {
            keeps.push(condition(spec, name, &self.is));
            kinds.push(entity::enum_name(spec, name));
        }
        let filtered: Vec<Filter> = self.filters.iter().map(|name| filter(spec, name)).collect();
        kinds.extend(
            filtered
                .iter()
                .filter(|one| !one.values.is_empty())
                .map(|one| one.kind.clone()),
        );
        kinds.sort();
        kinds.dedup();
        View {
            name: self.name.clone(),
            about: self.about.clone(),
            spec: path.to_owned(),
            schema: format!("{FOLDER}/{file}.xsd"),
            model: spec.name.clone(),
            table: spec.table.clone(),
            one: rules::snake(&spec.name),
            kinds,
            fields: slice(&fields),
            fields_said: said(&fields),
            filters: filtered,
            filters_said: slice(&filters),
            paged: slice(&paged),
            per_page: self.per_page.unwrap_or(PER_PAGE),
            keeps,
            by: by.to_owned(),
            direction: if descending { "desc" } else { "asc" },
            json: self.json.clone(),
            xml: self.xml.clone(),
            when: self.when.clone(),
            is_said: said(&self.is.iter().map(String::as_str).collect::<Vec<&str>>()),
            typed: self.fields.iter().map(|name| typed(spec, name)).collect(),
            file,
        }
    }
}

/// Whether `path` is a path a feed may answer at.
fn is_path(path: &str) -> bool {
    let Some(rest) = path.strip_prefix('/') else {
        return false;
    };
    !rest.is_empty()
        && rest.split('/').all(|segment| {
            !segment.is_empty()
                && segment != "."
                && segment != ".."
                && segment
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "-_.".contains(c))
        })
}

/// A line for each name `names`, the spec's `key`, has twice.
fn twice(key: &str, names: &[String]) -> Vec<String> {
    names
        .iter()
        .enumerate()
        .filter(|(at, name)| names.iter().take(*at).any(|other| other == *name))
        .map(|(_, name)| format!("`{key}` names `{name}` twice"))
        .collect()
}

/// `names`, said: "`a`, `b` and `c`".
fn said(names: &[&str]) -> String {
    let quoted: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    match quoted.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        Some((last, _)) => last.clone(),
        None => String::new(),
    }
}

/// Why `when`, `name`, and its values `is` cannot keep a feed of `spec` to
/// some rows.
fn kept(spec: &Spec, name: &str, is: &[String]) -> Vec<String> {
    let Some(field) = spec.field(name).filter(|field| field.ty == Type::Enum) else {
        return vec![format!(
            "`when` is `{name}`, which is no `enum` of `{}`",
            spec.name
        )];
    };
    if is.is_empty() {
        return vec![format!(
            "`when` is `{name}`, and `is` names none of its values"
        )];
    }
    let values = field.values.clone().unwrap_or_default();
    is.iter()
        .filter(|value| !values.contains(value))
        .map(|value| format!("`is` names `{value}`, which is no value of `{name}`"))
        .collect()
}

/// The condition that keeps `spec`'s rows to those whose `name` is one of
/// `is`, as Rust.
fn condition(spec: &Spec, name: &str, is: &[String]) -> String {
    let ty = entity::enum_name(spec, name);
    let values: Vec<String> = is
        .iter()
        .map(|value| format!("{ty}::{}", rules::pascal(value)))
        .collect();
    format!("{}::{name}.is_in([{}])", spec.name, values.join(", "))
}

/// The values of `spec`'s `enum` `name`.
fn valued(spec: &Spec, name: &str) -> Vec<Valued> {
    spec.field(name)
        .and_then(|field| field.values.clone())
        .unwrap_or_default()
        .into_iter()
        .map(|text| Valued {
            variant: rules::pascal(&text),
            text,
        })
        .collect()
}

/// The filter of `spec`'s field `name`.
fn filter(spec: &Spec, name: &str) -> Filter {
    let ty = spec.field(name).map(|field| field.ty);
    let values = if ty == Some(Type::Enum) {
        valued(spec, name)
    } else {
        Vec::new()
    };
    let words: Vec<&str> = values.iter().map(|value| value.text.as_str()).collect();
    let (rust, takes) = match ty {
        Some(Type::Int) => ("i32", "a whole number".to_owned()),
        Some(Type::Bigint) => ("i64", "a whole number".to_owned()),
        Some(Type::Bool) => ("bool", "`true` or `false`".to_owned()),
        Some(Type::Enum) => (
            "",
            format!("one of {}", said(&words).replace(" and ", " or ")),
        ),
        _ => ("String", "any text".to_owned()),
    };
    Filter {
        name: name.to_owned(),
        ty: rust,
        takes,
        kind: entity::enum_name(spec, name),
        values,
    }
}

/// `spec`'s field `name`, as the schema is given it.
fn typed(spec: &Spec, name: &str) -> Typed {
    let field = spec.field(name);
    let xsd = match field.map(|field| field.ty) {
        Some(Type::Int) => "xs:int",
        Some(Type::Bigint) => "xs:long",
        Some(Type::Decimal) => "xs:decimal",
        Some(Type::Bool) => "xs:boolean",
        Some(Type::Date) => "xs:date",
        Some(Type::Time) => "xs:time",
        Some(Type::Datetime) => "xs:dateTime",
        _ => "xs:string",
    };
    Typed {
        name: name.to_owned(),
        xsd,
        optional: field.is_some_and(|field| field.optional),
        values: if field.is_some_and(|field| field.ty == Type::Enum) {
            valued(spec, name)
        } else {
            Vec::new()
        },
    }
}

/// The app's feeds, each with its spec's path, in path order.
///
/// # Errors
///
/// [`Error::Specs`] naming each spec that is refused.
pub(crate) fn all(root: &Path) -> Result<Vec<(String, Feed)>, Error> {
    record::load(root, FOLDER, SUFFIX)
}

/// The entity each of `feeds` gives, with its spec's path.
///
/// # Errors
///
/// [`Error::Specs`] naming each feed whose entity there is not, or that it
/// cannot be of, and what [`entity::specs`] returns.
fn entities<'feeds>(
    root: &Path,
    feeds: &'feeds [(String, Feed)],
) -> Result<Vec<(&'feeds str, &'feeds Feed, Spec)>, Error> {
    let specs = entity::specs(root)?;
    let taken = taken(root)?;
    let mut out = Vec::new();
    let mut problems = Vec::new();
    for (at, (path, feed)) in feeds.iter().enumerate() {
        let Some((of, spec)) = specs.iter().find(|(_, spec)| spec.name == feed.entity) else {
            problems.push(format!(
                "{path}: `entity` is `{}`, and the app has no such entity",
                feed.entity
            ));
            continue;
        };
        let mut found = feed.misfit(spec, of);
        let others = feeds.iter().take(at).flat_map(|(_, other)| other.paths());
        let others: Vec<String> = others.collect();
        for one in feed.paths() {
            if taken.contains(&one) || others.contains(&one) {
                found.push(format!("`{one}` is a path the app answers at already"));
            }
        }
        problems.extend(found.into_iter().map(|line| format!("{path}: {line}")));
        out.push((path.as_str(), feed, spec.clone()));
    }
    if problems.is_empty() {
        Ok(out)
    } else {
        Err(Error::Specs(problems))
    }
}

/// The paths the app answers at that are no feed's.
fn taken(root: &Path) -> Result<Vec<String>, Error> {
    let mut out: Vec<String> = surface::served(root)?
        .into_iter()
        .filter(|one| one.feed.is_none())
        .map(|one| one.uri)
        .collect();
    out.sort();
    out.dedup();
    Ok(out)
}

/// `ignibyte make:feed`: the feed `given` describes.
///
/// # Errors
///
/// [`Error::Specs`] when it is refused; [`Error::Drift`] when the app is
/// behind its specs already; and what [`engine::apply`] returns.
pub(crate) fn make(root: &Path, given: Arguments<'_>, mode: Mode) -> Result<Vec<String>, Error> {
    let (when, is) = match given.when {
        None => (None, Vec::new()),
        Some(text) => {
            let Some((field, values)) = text.split_once(':') else {
                return Err(Error::Specs(vec![format!(
                    "`--when {text}` is not `<field>:<value>,<value>`"
                )]));
            };
            (
                Some(field.to_owned()),
                values.split(',').map(str::to_owned).collect(),
            )
        }
    };
    let feed = Feed {
        name: given.name.to_owned(),
        about: given.about.to_owned(),
        entity: given.entity.to_owned(),
        fields: given.fields,
        filters: given.filters,
        order: given.order.map(str::to_owned),
        when,
        is,
        json: given.json.map(str::to_owned),
        xml: given.xml.map(str::to_owned),
        per_page: given
            .per_page
            .map(|text| {
                text.parse().map_err(|_| {
                    Error::Specs(vec![format!("`--per-page {text}` is no number of rows")])
                })
            })
            .transpose()?,
    };
    let recipe = catalog::recipe("feed")?;
    let file = rules::snake(&feed.name);
    let path = render::path(&recipe, &recipe.output("spec")?.path, &[("file", &file)])?;
    let problems = feed.problems();
    if !problems.is_empty() {
        return Err(Error::Specs(problems));
    }
    entity::regenerate(root, Drops::Refused, None, Mode::Check)?;
    let mut feeds = all(root)?;
    let new = [(path, feed)];
    let seams: Vec<Planned> = plan(root, &new)?
        .into_iter()
        .filter(|one| one.kind == Kind::Seam)
        .collect();
    record::absent(root, &format!("make:feed {}", given.name), &seams)?;
    feeds.extend(new);
    feeds.sort_by(|(left, _), (right, _)| left.cmp(right));
    let mut out = engine::apply(root, &plan(root, &feeds)?, mode)?;
    if mode == Mode::Write {
        out.extend(entity::regenerate(root, Drops::Refused, None, mode)?);
    }
    Ok(out)
}

/// What `regenerate` writes for the app's feeds: nothing in an app that never
/// had one.
///
/// # Errors
///
/// [`Error::Specs`] naming each spec that is refused.
pub(crate) fn current(root: &Path) -> Result<Vec<Planned>, Error> {
    let feeds = all(root)?;
    let planned = plan(root, &feeds)?;
    let mut had = !feeds.is_empty();
    for one in &planned {
        had = had || engine::holds(root, one)?;
    }
    if had { Ok(planned) } else { Ok(Vec::new()) }
}

/// The app's feeds as the surface names them.
///
/// # Errors
///
/// What [`all`] returns.
pub(crate) fn items(root: &Path) -> Result<Vec<(&'static str, Item)>, Error> {
    Ok(all(root)?
        .into_iter()
        .map(|(path, feed)| {
            let item = Item {
                name: feed.name,
                about: Some(feed.about),
                path,
                ..Item::default()
            };
            ("feed", item)
        })
        .collect())
}

/// The routes of the app's feeds.
///
/// # Errors
///
/// What [`all`] returns.
pub(crate) fn served(root: &Path) -> Result<Vec<Served>, Error> {
    let mut out = Vec::new();
    for (_, feed) in all(root)? {
        let file = rules::snake(&feed.name);
        let mut routes = Vec::new();
        if let Some(json) = &feed.json {
            routes.push((json.clone(), "json"));
            routes.push((format!("{json}/{{id}}"), "row"));
        }
        if let Some(xml) = &feed.xml {
            routes.push((xml.clone(), "xml"));
        }
        out.extend(routes.into_iter().map(|(uri, function)| Served {
            method: "GET",
            uri,
            handler: format!("{file}::{function}"),
            page: None,
            action: None,
            files: None,
            feed: Some(feed.name.clone()),
            choices: None,
            roles: Vec::new(),
        }));
    }
    Ok(out)
}

/// Everything the recipe writes for `feeds`.
fn plan(root: &Path, feeds: &[(String, Feed)]) -> Result<Vec<Planned>, Error> {
    let recipe = catalog::recipe("feed")?;
    let given = entities(root, feeds)?;
    let views: Vec<View> = given
        .iter()
        .map(|(path, feed, spec)| feed.view(path, spec))
        .collect();
    let mut out = Vec::new();
    for output in &recipe.outputs {
        match output.kind {
            Kind::Seam => out.extend(feeds.iter().map(|(path, feed)| Planned {
                path: path.clone(),
                kind: output.kind,
                recipe: recipe.id.clone(),
                text: feed.text(),
                region: None,
                anchor: None,
            })),
            Kind::Wire => out.push(outputs::planned(&recipe, output)?),
            Kind::Generated | Kind::Region | Kind::Once => {
                if output.path.contains("{{") {
                    for view in views
                        .iter()
                        .filter(|view| output.id != SCHEMA || view.xml.is_some())
                    {
                        let names = [("file", view.file.as_str())];
                        out.push(outputs::rendered(&recipe, output, &names, view)?);
                    }
                } else {
                    let listing = Listing { feeds: &views };
                    out.push(outputs::rendered(&recipe, output, &[], &listing)?);
                }
            }
        }
    }
    Ok(out)
}

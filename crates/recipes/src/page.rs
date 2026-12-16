//! The `page` recipe: `ignibyte make:page <Name>` gives the app a page of
//! its own. The page's spec, its handler and its React page are seams; the
//! routes and the nav's links are generated from every spec in `pages/`.
//!
//! A spec may hold a list, a form, or the app's users with the form that adds
//! one (`make:list`, `make:form`, `make:members`). Such a page is written by
//! that recipe's templates, and is a page in all else.

use std::path::Path;

use ignibyte_vibe::Given;
use ignibyte_vibe::Placed;
use ignibyte_vibe::Rebuilt;
use serde::{Deserialize, Serialize};
use toml::Table;
use toml::Value;

use crate::catalog;
use crate::catalog::Kind;
use crate::compose;
use crate::compose::Block;
use crate::compose::ByHand;
use crate::compose::Composed;
use crate::compose::Library;
use crate::compose::Regions;
use crate::compose::Scope;
use crate::compose::Target;
use crate::compose::Template;
use crate::crud::{self, Listed};
use crate::engine::{self, Mode, Planned};
use crate::error::Error;
use crate::form::Form;
use crate::icons;
use crate::library;
use crate::list::List;
use crate::members;
use crate::part;
use crate::record::{self, Record};
use crate::render;
use crate::role;
use crate::role::Access;
use crate::rules;
use crate::shell;
use crate::surface::Served;
use crate::vibe;
use crate::vibe::Taken;

/// The folder the specs are in.
const SPECS: &str = "pages";

/// What a spec's file name ends in.
const SUFFIX: &str = ".page.toml";

/// The paths the shell's own routes have.
const SHELL: [&str; 3] = ["/sign-in", "/sign-out", "/account"];

/// One page of the app's own.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Spec {
    /// The React component, in Pascal case.
    name: String,
    /// The path the page answers at.
    path: String,
    /// The text of the page's link in the nav.
    label: String,
    /// The icon of that link.
    icon: Option<String>,
    /// The group of the nav it stands in.
    group: Option<String>,
    /// Who may open the page.
    access: Access,
    /// What kind of page it is; a page without one is refused.
    template: Option<Template>,
    /// The layout it stands in; the app's when left out.
    layout: Option<String>,
    /// Its title; the label when left out.
    title: Option<Value>,
    /// The hash of the draft it was made from, when it was: its likeness is
    /// held to that draft until the line is taken out.
    vibe: Option<String>,
    /// What its handler gives a plain page, each name with its type.
    #[serde(default)]
    given: Table,
    /// The layout's other props.
    #[serde(default)]
    frame: Table,
    /// The components of each region.
    #[serde(default)]
    regions: Regions,
    /// The list it shows, when `make:list` made it.
    list: Option<List>,
    /// The form it shows, when `make:form` made it.
    form: Option<Form>,
    /// The list of the app's users, when `make:members` made it.
    members: Option<List>,
}

/// What `make:page` was given.
#[derive(Debug)]
pub(crate) struct Arguments<'given> {
    /// The page's name.
    pub(crate) name: &'given str,
    /// `--path`.
    pub(crate) path: Option<&'given str>,
    /// `--label`.
    pub(crate) label: Option<&'given str>,
    /// `--icon`.
    pub(crate) icon: Option<&'given str>,
    /// `--group`.
    pub(crate) group: Option<&'given str>,
    /// `--access`.
    pub(crate) access: Option<&'given str>,
    /// `--vibe`: whether the page is made from its draft.
    pub(crate) vibe: bool,
    /// The list of `make:list`.
    pub(crate) list: Option<List>,
    /// The form of `make:form`.
    pub(crate) form: Option<Form>,
    /// The users of `make:members`.
    pub(crate) members: Option<List>,
}

/// What the templates are given for one page.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Page {
    /// The React component.
    pub(crate) name: String,
    /// The handler's module.
    file: String,
    /// The path.
    path: String,
    /// The title and the nav link's text.
    label: String,
    /// The nav link's icon.
    icon: Option<String>,
    /// The nav link's group.
    group: Option<String>,
    /// The spec's path in the app.
    spec: String,
    /// Whether it is for a signed-in user.
    signed: bool,
    /// The roles it is for, as a Rust slice; none when any signed-in user may
    /// open it.
    named: Option<String>,
    /// The same as the JSON of its link.
    links: Option<String>,
    /// Whether it has a form, which is posted to its path.
    form: bool,
}

/// What the template of the module of the lists, the forms or the members is
/// given.
#[derive(Debug, Serialize)]
struct Halves<'pages> {
    /// The file of each one's generated half.
    files: &'pages [String],
}

/// What the routes' template is given.
#[derive(Debug, Serialize)]
struct Routes<'pages> {
    /// The pages anyone may open.
    open: Vec<&'pages Page>,
    /// The pages for a signed-in user.
    signed: Vec<&'pages Page>,
    /// The handler modules, as a `use` list.
    handlers: String,
    /// Whether one of them is for some roles.
    only: bool,
}

impl Spec {
    /// The spec `make:page`'s arguments describe.
    ///
    /// # Errors
    ///
    /// One line for each of what [`Spec::problems`] finds.
    fn from_arguments(arguments: &Arguments<'_>) -> Result<Self, Vec<String>> {
        let access = arguments.access.map_or(Access::User, Access::parse);
        let words = rules::snake(arguments.name);
        let spec = Self {
            name: arguments.name.to_owned(),
            path: arguments
                .path
                .map_or_else(|| format!("/{}", words.replace('_', "-")), str::to_owned),
            label: arguments
                .label
                .map_or_else(|| rules::sentence(&words), str::to_owned),
            icon: arguments.icon.map(str::to_owned),
            group: arguments.group.map(str::to_owned),
            access,
            template: Some(if arguments.list.is_some() || arguments.members.is_some() {
                Template::List
            } else if arguments.form.is_some() {
                Template::Form
            } else {
                Template::Plain
            }),
            layout: None,
            title: None,
            vibe: None,
            given: Table::new(),
            frame: Table::new(),
            regions: Regions::new(),
            list: arguments.list.clone(),
            form: arguments.form.clone(),
            members: arguments.members.clone(),
        };
        let spec = Self {
            regions: Regions::from([("main".to_owned(), spec.begun())]),
            ..spec
        };
        let problems = spec.problems();
        if problems.is_empty() {
            Ok(spec)
        } else {
            Err(problems)
        }
    }

    /// The handler's module and the spec's file stem: the name in snake
    /// case.
    fn file(&self) -> String {
        rules::snake(&self.name)
    }

    /// The recipe that writes the page.
    const fn recipe(&self) -> &'static str {
        match (&self.list, &self.form, &self.members) {
            (Some(_), _, _) => "list",
            (None, Some(_), _) => "form",
            (None, None, Some(_)) => "members",
            (None, None, None) => "page",
        }
    }

    /// The spec with what the draft whose hash is `stamp` became.
    fn drafted(self, rebuilt: &Rebuilt, stamp: String) -> Self {
        let text = |text: &str| Value::String(text.to_owned());
        let mut frame = Table::new();
        if let Some(about) = &rebuilt.about {
            frame.insert("about".to_owned(), text(about));
        }
        if rebuilt.centered {
            frame.insert("align".to_owned(), text("center"));
        }
        if let Some(width) = rebuilt.width {
            frame.insert("width".to_owned(), text(width));
        }
        let blocks = |all: &[Placed]| all.iter().map(placed).collect::<Vec<Block>>();
        let regions = [("actions", &rebuilt.actions), ("main", &rebuilt.main)]
            .into_iter()
            .filter(|(_, all)| !all.is_empty())
            .map(|(name, all)| (name.to_owned(), blocks(all)))
            .collect();
        Self {
            template: Some(Template::Plain),
            title: (rebuilt.title != self.label).then(|| text(&rebuilt.title)),
            vibe: Some(stamp),
            frame,
            regions,
            ..self
        }
    }

    /// What a new page's `main` region holds.
    fn begun(&self) -> Vec<Block> {
        let given = |names: &[&'static str]| -> Vec<(&str, Value)> {
            names
                .iter()
                .map(|name| (*name, compose::from(name)))
                .collect()
        };
        let text = |text: &str| Value::String(text.to_owned());
        let form = |fields: &str, submit: &str| {
            vec![
                ("fields", compose::from(fields)),
                ("action", compose::from("path")),
                ("method", text("post")),
                ("submit", text(submit)),
            ]
        };
        let list = || {
            Block::new(
                "ListView",
                given(&[
                    "fields", "rows", "path", "item", "search", "filters", "values", "options",
                    "sorts", "order", "totals", "sums", "empty",
                ]),
            )
        };
        if self.list.is_some() {
            vec![list()]
        } else if self.form.is_some() {
            let mut props = form("fields", "Send");
            props.push(("cancel", text("/")));
            vec![Block::new("FormView", props)]
        } else if self.members.is_some() {
            vec![
                list(),
                Block::new("Heading", vec![("level", Value::Integer(2))]).saying("Add someone"),
                Block::new("FormView", form("form", "Add")),
            ]
        } else {
            vec![Block::new("Card", Vec::new()).holding(vec![
                Block::new("CardHeader", Vec::new()).holding(vec![
                    Block::new("CardTitle", Vec::new()).saying(&self.label),
                    Block::new("CardDescription", Vec::new()).saying("Nothing is here yet."),
                ]),
            ])]
        }
    }

    /// What the page's recipe gives it.
    fn scope(&self, all: &[Listed<'_>]) -> Scope {
        let file = self.file();
        let mut half = vec![
            "empty", "fields", "filters", "item", "path", "sorts", "totals",
        ];
        match (&self.list, &self.form, &self.members) {
            (None, Some(_), _) => Scope {
                half: Some((format!("@/forms/{file}"), vec!["fields", "path"])),
                ..Scope::default()
            },
            (None, None, None) => Scope {
                types: all
                    .iter()
                    .map(|(_, spec)| (spec.name.clone(), format!("@/types/{}", spec.file())))
                    .collect(),
                ..Scope::default()
            },
            (list, _, _) => {
                let folder = if list.is_some() {
                    "lists"
                } else {
                    half.insert(3, "form");
                    "members"
                };
                Scope {
                    half: Some((format!("@/{folder}/{file}"), half)),
                    props: Some((
                        "Props",
                        vec![
                            ("rows", "rows"),
                            ("search", "search"),
                            ("filters", "values"),
                            ("options", "options"),
                            ("order", "order"),
                            ("totals", "sums"),
                        ],
                    )),
                    ..Scope::default()
                }
            }
        }
    }

    /// The page's React file, as the spec at `at` composes it.
    ///
    /// # Errors
    ///
    /// What [`compose::file`] returns.
    fn page(
        &self,
        root: &Path,
        at: &str,
        library: &Library,
        all: &[Listed<'_>],
    ) -> Result<Planned, Error> {
        let recipe = catalog::recipe(self.recipe())?;
        let text = match engine::read(&root.join(at))? {
            // A page made again from its draft has a new spec.
            Some(text) if toml::from_str::<Self>(&text).is_ok_and(|held| held == *self) => text,
            _ => self.text(),
        };
        let label = Value::String(self.label.clone());
        let composed = Composed {
            template: self.template.unwrap_or(Template::Plain),
            layout: self.layout.as_deref(),
            title: self.title.as_ref().unwrap_or(&label),
            frame: &self.frame,
            given: &self.given,
            regions: &self.regions,
        };
        let target = Target {
            name: &self.name,
            command: &format!("ignibyte make:{}", recipe.id),
            recipe: &recipe.id,
            path: render::path(
                &recipe,
                &recipe.output("page")?.path,
                &[("name", &self.name)],
            )?,
            route: Some(&self.path),
            by_hand: ByHand::Kept,
        };
        compose::file(
            root,
            at,
            &text,
            &composed,
            target,
            library,
            &self.scope(all),
        )
    }

    /// The spec's text, as its command writes it.
    fn text(&self) -> String {
        format!(
            "name = \"{}\"\npath = \"{}\"\nlabel = \"{}\"\n{}{}access = {}\n{}{}{}{}{}{}{}{}{}{}",
            self.name,
            self.path,
            self.label,
            line("icon", self.icon.clone().map(Value::String).as_ref()),
            line("group", self.group.clone().map(Value::String).as_ref()),
            self.access,
            line(
                "template",
                self.template
                    .map(|one| Value::String(one.name().to_owned()))
                    .as_ref()
            ),
            line("layout", self.layout.clone().map(Value::String).as_ref()),
            line("title", self.title.as_ref()),
            line("vibe", self.vibe.clone().map(Value::String).as_ref()),
            table("given", &self.given),
            table("frame", &self.frame),
            compose::written(&self.regions),
            table_of("list", self.list.as_ref()),
            self.form.as_ref().map(Form::text).unwrap_or_default(),
            table_of("members", self.members.as_ref())
        )
    }
}

impl Record for Spec {
    fn name(&self) -> &str {
        &self.name
    }

    /// What in the spec cannot be a page, one line each.
    fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !rules::is_pascal(&self.name) {
            out.push(format!(
                "`{}` is not a page's name: Pascal case, as `Reports` or `SalesReport`",
                self.name
            ));
        } else if rules::is_keyword(&self.file()) {
            out.push(format!(
                "`{}` gives the handler module `{}`, which is a Rust keyword",
                self.name,
                self.file()
            ));
        }
        let segment = |text: &str| {
            !text.is_empty()
                && text
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        };
        if !self
            .path
            .strip_prefix('/')
            .is_some_and(|rest| rest.split('/').all(segment))
        {
            out.push(format!(
                "the path `{}` is not one a page has: `/` then segments of lower-case \
                 letters, digits and `-`, with no parameter",
                self.path
            ));
        }
        if !rules::is_label(&self.label) {
            out.push(format!(
                "the label `{}` is not one: letters, digits, spaces and `-`",
                self.label
            ));
        }
        out.extend(nav_problems(self.icon.as_deref(), self.group.as_deref()));
        if self.template.is_none() {
            out.push(
                "it names no `template`, so nothing composes its page; give it `list`, `detail`, \
                 `form` or `plain`, and its components as `[[regions.main]]`"
                    .to_owned(),
            );
        }
        let tables = [
            self.list.is_some(),
            self.form.is_some(),
            self.members.is_some(),
        ];
        if tables.iter().filter(|has| **has).count() > 1 {
            out.push(
                "it has more than one of `[list]`, `[form]` and `[members]`; a page has one"
                    .to_owned(),
            );
        }
        if let Some(form) = &self.form {
            out.extend(form.problems(&self.name));
        }
        out
    }
}

/// Why an entry of the nav cannot have `icon` or stand in `group`, one line
/// each.
pub(crate) fn nav_problems(icon: Option<&str>, group: Option<&str>) -> Vec<String> {
    let mut out = Vec::new();
    out.extend(
        icon.and_then(icons::refused)
            .map(|line| format!("`icon`: {line}")),
    );
    if let Some(group) = group.filter(|group| !rules::is_label(group)) {
        out.push(format!(
            "the group `{group}` is not one: letters, digits, spaces and `-`"
        ));
    }
    out
}

/// A component of a draft, as a page's spec has it.
fn placed(from: &Placed) -> Block {
    Block {
        component: from.component.clone(),
        props: from
            .props
            .iter()
            .map(|(name, given)| {
                let value = match given {
                    Given::Text(text) => Value::String(text.clone()),
                    Given::Number(number) => Value::Integer(*number),
                    Given::Flag(flag) => Value::Boolean(*flag),
                };
                (name.clone(), value)
            })
            .collect(),
        text: from.text.clone(),
        holds: from.holds.iter().map(placed).collect(),
    }
}

/// The line giving `key` the value `value`; nothing for none.
fn line(key: &str, value: Option<&Value>) -> String {
    value
        .map(|value| format!("{key} = {}\n", compose::toml(value)))
        .unwrap_or_default()
}

/// The table `name` that is `list`; nothing for none.
fn table_of(name: &str, list: Option<&List>) -> String {
    list.map(|list| list.text(name)).unwrap_or_default()
}

/// The table `name` with a line for each of `held`; nothing for none.
fn table(name: &str, held: &Table) -> String {
    if held.is_empty() {
        return String::new();
    }
    let lines: String = held
        .iter()
        .map(|(key, value)| line(key, Some(value)))
        .collect();
    format!("\n[{name}]\n{lines}")
}

/// Each page that was made from a draft and is held to it, by its name, with
/// the draft's SHA-256.
///
/// # Errors
///
/// What [`record::load`] returns.
pub(crate) fn drafted(root: &Path) -> Result<Vec<(String, String)>, Error> {
    let pages: Vec<(String, Spec)> = record::load(root, SPECS, SUFFIX)?;
    Ok(pages
        .into_iter()
        .filter_map(|(_, spec)| Some((spec.name, spec.vibe?)))
        .collect())
}

/// `ignibyte make:page`, `make:list`, `make:form` and `make:members`: the page
/// `arguments` describe. `all` are the app's entities.
///
/// # Errors
///
/// [`Error::Refused`] when the app has no shell or a file the page would
/// write exists; [`Error::Specs`] when the arguments are not a page or its
/// path is taken; and what [`engine::apply`] returns.
pub(crate) fn make(
    root: &Path,
    arguments: &Arguments<'_>,
    all: &[Listed<'_>],
    mode: Mode,
) -> Result<Vec<String>, Error> {
    if !shell::present(root)? {
        return Err(Error::Refused(
            "the app has no shell, which a page stands in; run `ignibyte make:shell` first"
                .to_owned(),
        ));
    }
    if arguments.vibe {
        return made_again(root, arguments, all, mode);
    }
    let spec = Spec::from_arguments(arguments).map_err(Error::Specs)?;
    absent(root, &spec, &["spec", "handler", "page"])?;
    let plan = joined(root, spec, &library::shelf(root, &[])?, all)?;
    engine::apply(root, &icons::with(root, plan)?, mode)
}

/// `ignibyte make:page --vibe`: the page `arguments` describe, made from its
/// draft. A page made from one before is made again once its React file is
/// removed, and keeps its spec, its handler and its components.
///
/// # Errors
///
/// What [`make`] returns, and what [`vibe::taken`] does.
fn made_again(
    root: &Path,
    arguments: &Arguments<'_>,
    all: &[Listed<'_>],
    mode: Mode,
) -> Result<Vec<String>, Error> {
    let Taken { rebuilt, stamp } = vibe::taken(root, arguments.name)?;
    let pages: Vec<(String, Spec)> = record::load(root, SPECS, SUFFIX)?;
    let before = pages
        .into_iter()
        .find(|(_, spec)| spec.name == arguments.name && spec.vibe.is_some());
    let parts = library::lifted(&rebuilt.parts, arguments.name)?;
    let components: Vec<String> = parts.iter().map(|part| part.path.clone()).collect();
    let library = library::shelf(root, &parts)?;
    let mut plan = if let Some((at, spec)) = before {
        absent(root, &spec, &["page"])?;
        let drafted = spec.clone().drafted(&rebuilt, stamp);
        let changed = drafted != spec;
        let mut plan = joined(root, drafted, &library, all)?;
        // The draft is what the spec is written from, this time too. One that
        // says the same stays as the app has it, its comments with it.
        for planned in plan
            .iter_mut()
            .filter(|planned| changed && planned.path == at)
        {
            planned.kind = Kind::Generated;
        }
        plan
    } else {
        let label = arguments
            .label
            .or(Some(rebuilt.title.as_str()).filter(|title| rules::is_label(title)));
        let spec = Spec::from_arguments(&Arguments {
            label,
            list: None,
            form: None,
            members: None,
            ..*arguments
        })
        .map_err(Error::Specs)?
        .drafted(&rebuilt, stamp);
        absent(root, &spec, &["spec", "handler", "page"])?;
        record::absent(
            root,
            &format!("make:page {} --vibe", arguments.name),
            &parts,
        )?;
        joined(root, spec, &library, all)?
    };
    plan.extend(parts);
    let plan = icons::with(root, plan)?;
    let mut written = Vec::new();
    let mut kept = Vec::new();
    for planned in &plan {
        if planned.kind != Kind::Seam || !planned.path.starts_with("resources/js/") {
            continue;
        }
        if engine::read(&root.join(&planned.path))?.is_none() {
            written.push(planned.path.clone());
        } else if components.contains(&planned.path) {
            kept.push(format!(
                "kept {}; remove it to have it made again from the draft",
                planned.path
            ));
        }
    }
    let mut lines = engine::apply(root, &plan, mode)?;
    if mode == Mode::Write {
        vibe::formatted(root, &written)?;
        lines.extend(kept);
        lines.extend(vibe::told(&vibe::path(arguments.name), &rebuilt.lost));
    }
    Ok(lines)
}

/// Refuses when a file of `spec`'s page, one of its recipe's outputs `ids`,
/// is there.
fn absent(root: &Path, spec: &Spec, ids: &[&str]) -> Result<(), Error> {
    let recipe = catalog::recipe(spec.recipe())?;
    let file = spec.file();
    let names = [("file", file.as_str()), ("name", spec.name.as_str())];
    for id in ids {
        let path = render::path(&recipe, &recipe.output(id)?.path, &names)?;
        if engine::read(&root.join(&path))?.is_some() {
            let way = if spec.vibe.is_some() && ids.len() == 1 {
                "remove it to have the page made again from its draft"
            } else {
                "choose another name"
            };
            return Err(Error::Refused(format!(
                "`{path}` exists, which `make:{} {}` would write; {way}",
                recipe.id, spec.name
            )));
        }
    }
    Ok(())
}

/// Everything written for the app's pages, with `spec` among them.
///
/// # Errors
///
/// [`Error::Specs`] naming each page that cannot be.
fn joined(
    root: &Path,
    spec: Spec,
    library: &Library,
    all: &[Listed<'_>],
) -> Result<Vec<Planned>, Error> {
    let mut pages: Vec<(String, Spec)> = record::load(root, SPECS, SUFFIX)?;
    pages.retain(|(_, other)| other.name != spec.name);
    // The new page is last, so a path two pages want is refused as its.
    pages.push((format!("{SPECS}/{}{SUFFIX}", spec.file()), spec));
    let refused = refused(&pages, all, &role::names(root)?, &part::checks(root)?);
    if !refused.is_empty() {
        return Err(Error::Specs(refused));
    }
    pages.sort_by(|(left, _), (right, _)| left.cmp(right));
    plan(root, &pages, library, all, &crud::with(root, all)?)
}

/// What `regenerate` writes for the pages: the whole plan of every spec in
/// `pages/`, and nothing in an app that never had one.
///
/// # Errors
///
/// [`Error::Specs`] naming each spec that is refused.
pub(crate) fn current(root: &Path, all: &[Listed<'_>]) -> Result<Vec<Planned>, Error> {
    given(root, all, &crud::with(root, all)?)
}

/// The routes of the app's own pages: each is shown at its path, and one
/// with a form is posted to it.
///
/// # Errors
///
/// [`Error::Specs`] naming each spec that is refused.
pub(crate) fn served(root: &Path) -> Result<Vec<Served>, Error> {
    let pages: Vec<(String, Spec)> = record::load(root, SPECS, SUFFIX)?;
    let mut out = Vec::new();
    for (_, spec) in &pages {
        let route = |method: &'static str, function: &str| Served {
            method,
            uri: spec.path.clone(),
            handler: format!("{}::{function}", spec.file()),
            page: spec.name.clone(),
            roles: spec.access.roles().to_vec(),
        };
        out.push(route("GET", "show"));
        if spec.form.is_some() || spec.members.is_some() {
            out.push(route("POST", "submit"));
        }
    }
    Ok(out)
}

/// [`current`], for an app whose `cruds` are these.
///
/// # Errors
///
/// What [`current`] returns.
pub(crate) fn given(
    root: &Path,
    all: &[Listed<'_>],
    cruds: &[Listed<'_>],
) -> Result<Vec<Planned>, Error> {
    let pages = record::load(root, SPECS, SUFFIX)?;
    let mut out = if pages.is_empty() {
        Vec::new()
    } else {
        plan(root, &pages, &library::shelf(root, &[])?, all, cruds)?
    };
    // Where the last one of a kind is gone, what declared them is rewritten
    // empty.
    for id in ["list", "form", "members", "page"] {
        let recipe = catalog::recipe(id)?;
        let output = recipe.output(if id == "page" { "routes" } else { "module" })?;
        let has = pages
            .iter()
            .any(|(_, spec)| id == "page" || spec.recipe() == id);
        if !has && engine::read(&root.join(&output.path))?.is_some() {
            out.extend(listing(id, &[])?);
        }
    }
    Ok(out)
}

/// What declares the pages `shown`, when `id` is `page`, or the generated
/// halves of those of the recipe `id`, and the lines that call it.
fn listing(id: &str, shown: &[Page]) -> Result<Vec<Planned>, Error> {
    let recipe = catalog::recipe(id)?;
    let files: Vec<String> = shown.iter().map(|page| page.file.clone()).collect();
    if id != "page" {
        let module = recipe.output("module")?;
        return Ok(vec![
            crud::rendered(&recipe, module, &[], &Halves { files: &files })?,
            shell::planned(&recipe, recipe.output("module-wire")?)?,
        ]);
    }
    let (signed, open): (Vec<&Page>, Vec<&Page>) = shown.iter().partition(|page| page.signed);
    let mut out = vec![crud::rendered(
        &recipe,
        recipe.output("routes")?,
        &[],
        &Routes {
            open,
            only: signed.iter().any(|page| page.named.is_some()),
            signed,
            handlers: files.join(", "),
        },
    )?];
    let region = recipe.output("handlers-module")?;
    out.push(Planned {
        path: region.path.clone(),
        kind: region.kind,
        recipe: recipe.id.clone(),
        text: files
            .iter()
            .map(|file| format!("pub mod {file};\n"))
            .collect(),
        region: region.region.clone(),
        anchor: None,
    });
    for id in ["routes-module", "routes-wire", "nav-wire"] {
        out.push(shell::planned(&recipe, recipe.output(id)?)?);
    }
    Ok(out)
}

/// Why a page of `pages` cannot be, given the app's entities `all`, one
/// line each: the shell has its path, the path is under an entity's table,
/// an earlier page has it, it is for none of the app's `roles`, its form
/// names none of the app's `checks`, or its list or its `[members]` is
/// refused.
fn refused(
    pages: &[(String, Spec)],
    all: &[Listed<'_>],
    roles: &[String],
    checks: &[String],
) -> Vec<String> {
    let mut out = Vec::new();
    for (nth, (at, spec)) in pages.iter().enumerate() {
        let unknown = spec.access.problems("access", roles);
        out.extend(unknown.into_iter().map(|line| format!("{at}: {line}")));
        let path = &spec.path;
        let first = path.split('/').nth(1).unwrap_or_default();
        if SHELL.contains(&path.as_str()) {
            out.push(format!("{at}: the path `{path}` is the shell's"));
        } else if all.iter().any(|(_, entity)| entity.table == first) {
            out.push(format!(
                "{at}: the path `{path}` is under `/{first}`, an entity's table and its \
                 crud's paths"
            ));
        }
        let earlier = pages
            .iter()
            .take(nth)
            .find(|(_, other)| other.path == *path);
        if let Some((other, _)) = earlier {
            out.push(format!("{at}: the path `{path}` is {other}'s"));
        }
        if let Some(form) = &spec.form {
            let unknown = form.unchecked(checks);
            out.extend(unknown.into_iter().map(|line| format!("{at}: {line}")));
        }
        if let Some(list) = &spec.list {
            let mut problems = list.problems(&spec.access, all);
            problems.extend(list.strangers(all, roles));
            out.extend(problems.into_iter().map(|line| format!("{at}: {line}")));
        }
        if let Some(list) = &spec.members {
            let problems = members::problems(list, &spec.access);
            out.extend(problems.into_iter().map(|line| format!("{at}: {line}")));
        }
    }
    out
}

/// Everything the four recipes write for `pages`, given the app's entities
/// `all` and those of them with a crud.
///
/// # Errors
///
/// [`Error::Specs`] naming each page that cannot be.
fn plan(
    root: &Path,
    pages: &[(String, Spec)],
    library: &Library,
    all: &[Listed<'_>],
    cruds: &[Listed<'_>],
) -> Result<Vec<Planned>, Error> {
    let refused = refused(pages, all, &role::names(root)?, &part::checks(root)?);
    if !refused.is_empty() {
        return Err(Error::Specs(refused));
    }
    let mut out = Vec::new();
    let mut shown = Vec::new();
    let (mut lists, mut forms, mut adding) = (Vec::new(), Vec::new(), Vec::new());
    for (at, spec) in pages {
        let recipe = catalog::recipe(spec.recipe())?;
        let page = Page {
            name: spec.name.clone(),
            file: spec.file(),
            path: spec.path.clone(),
            label: spec.label.clone(),
            icon: spec.icon.clone(),
            group: spec.group.clone(),
            spec: at.clone(),
            signed: spec.access != Access::Anyone,
            named: spec.access.rust(),
            links: spec.access.json(),
            form: spec.form.is_some() || spec.members.is_some(),
        };
        let names = [("file", page.file.as_str()), ("name", page.name.as_str())];
        let output = recipe.output("spec")?;
        out.push(Planned {
            path: at.clone(),
            kind: output.kind,
            recipe: recipe.id.clone(),
            text: spec.text(),
            region: None,
            anchor: None,
        });
        let list = spec
            .list
            .as_ref()
            .and_then(|list| list.view(&page, &spec.access, all, cruds));
        let form = spec.form.as_ref().map(|form| form.view(&page));
        let users = spec
            .members
            .as_ref()
            .and_then(|list| members::view(list, &page));
        let own: &[&str] = if list.is_some() || form.is_some() || users.is_some() {
            &["handler", "half", "fields"]
        } else {
            &["handler"]
        };
        for id in own {
            let output = recipe.output(id)?;
            out.push(match (&list, &form, &users) {
                (Some(view), _, _) => crud::rendered(&recipe, output, &names, view)?,
                (None, Some(view), _) => crud::rendered(&recipe, output, &names, view)?,
                (None, None, Some(view)) => crud::rendered(&recipe, output, &names, view)?,
                (None, None, None) => crud::rendered(&recipe, output, &names, &page)?,
            });
        }
        out.push(spec.page(root, at, library, all)?);
        if list.is_some() {
            lists.push(page.clone());
        } else if form.is_some() {
            forms.push(page.clone());
        } else if users.is_some() {
            adding.push(page.clone());
        }
        shown.push(page);
    }
    for (id, pages) in [
        ("list", &lists),
        ("form", &forms),
        ("members", &adding),
        ("page", &shown),
    ] {
        if !pages.is_empty() {
            out.extend(listing(id, pages)?);
        }
    }
    Ok(out)
}

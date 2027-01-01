//! The `page` recipe: `ignibyte make:page <Name>` gives the app a page of
//! its own. The page's spec and its handler are seams; its template is composed
//! from the spec, and the routes and the nav's links are generated from every
//! spec in `pages/`.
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

use crate::action;
use crate::catalog;
use crate::catalog::Kind;
use crate::catalog::Recipe;
use crate::compose;
use crate::compose::Block;
use crate::compose::Composed;
use crate::compose::Library;
use crate::compose::Made;
use crate::compose::Regions;
use crate::compose::Target;
use crate::compose::Template;
use crate::crud;
use crate::crud::Cruds;
use crate::crud::Listed;
use crate::dashboard;
use crate::dashboard::Panel;
use crate::engine::{self, Mode, Planned};
use crate::entity;
use crate::error::Error;
use crate::export;
use crate::form::Form;
use crate::frame;
use crate::frame::Framed;
use crate::frame::Link;
use crate::icons;
use crate::inbox;
use crate::library;
use crate::list::List;
use crate::members;
use crate::outputs;
use crate::part;
use crate::record::{self, Record};
use crate::render;
use crate::role;
use crate::role::Access;
use crate::row::{self, Show};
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

/// The outputs of a recipe of pages that its pages share, beside its module.
const SHARED: [&str; 3] = ["core", "shown", "answer"];

/// The templates of the shell's own pages, which no other page may have.
const TAKEN: [&str; 6] = [
    "account",
    "error",
    "error-print",
    "error-public",
    "sign-in",
    "welcome",
];

/// The layout a row's page for anyone stands in when its spec names none.
const PUBLIC: &str = "Public";

/// One page of the app's own.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Spec {
    /// The page, in Pascal case.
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
    /// What it counts, when `make:dashboard` made it.
    #[serde(default)]
    panels: Vec<Panel>,
    /// What a row's page shows, when it says so rather than its crud.
    #[serde(default)]
    shows: Vec<Show>,
    /// What the row of a row's page is called, each field in braces: its title
    /// unless it says another.
    called: Option<String>,
    /// Whether a guest who opens `/` is sent to it, a page for anyone.
    #[serde(default)]
    for_guests: bool,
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
    /// `--layout`.
    pub(crate) layout: Option<&'given str>,
    /// The list of `make:list`.
    pub(crate) list: Option<List>,
    /// The path a row's page is under; none when the list's entity has no crud.
    pub(crate) item: Option<String>,
    /// The form of `make:form`.
    pub(crate) form: Option<Form>,
    /// The users of `make:members`.
    pub(crate) members: Option<List>,
    /// The panels of `make:dashboard`.
    pub(crate) panels: Vec<Panel>,
    /// The version of the migration the first members page writes.
    pub(crate) at: Option<&'given str>,
    /// `--show`, what a row's page shows.
    pub(crate) shows: Vec<Show>,
    /// `--called`, what the row of a row's page is called.
    pub(crate) called: Option<&'given str>,
    /// `--for-guests`, whether a guest who opens `/` is sent to the page.
    pub(crate) for_guests: bool,
}

/// What the templates are given for one page.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Page {
    /// The page, in Pascal case.
    pub(crate) name: String,
    /// The handler's module.
    file: String,
    /// The page's template, as `pages.sales-report`.
    view: String,
    /// The path.
    path: String,
    /// The spec's path in the app.
    spec: String,
    /// Whether it is for a signed-in user.
    signed: bool,
    /// The roles it is for, as a Rust slice; none when any signed-in user may
    /// open it.
    named: Option<String>,
    /// What is posted to it: its form, or a members page's, beside which its
    /// members' pages are routed; none when nothing is.
    form: Option<Posted>,
    /// The fields of files a row's page for anyone gives back under itself.
    files: Vec<String>,
}

/// What a page with a form is posted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Posted {
    /// Its own form.
    Form,
    /// The users of a members page, each with a page of their own.
    Members,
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
    /// Whether one of them is a members page, whose members' pages are routed
    /// to its generated half.
    members: bool,
    /// Whether one of them gives files back, from its generated half.
    rows: bool,
}

/// What the template of the module of the lists, the forms or the members is
/// given.
#[derive(Debug, Serialize)]
struct Halves<'pages> {
    /// The file of each one's generated half.
    files: &'pages [String],
}

impl Spec {
    /// The spec `make:page`'s arguments describe.
    ///
    /// # Errors
    ///
    /// One line for each of what [`Spec::problems`] finds.
    fn from_arguments(arguments: &Arguments<'_>) -> Result<Self, Vec<String>> {
        let words = rules::snake(arguments.name);
        let text = |text: &str| Value::String(text.to_owned());
        let path = arguments
            .path
            .map_or_else(|| format!("/{}", words.replace('_', "-")), str::to_owned);
        let lists = arguments.list.is_some() || arguments.members.is_some();
        let access = arguments.access.map_or(Access::User, Access::parse);
        let is_row = row::Parameter::of(&path).is_some();
        // A row's page or a list for anyone shows nothing of a signed-in user's.
        let layout = arguments.layout.map(str::to_owned).or_else(|| {
            ((is_row || arguments.list.is_some()) && access == Access::Anyone)
                .then(|| PUBLIC.to_owned())
        });
        let spec = Self {
            name: arguments.name.to_owned(),
            label: arguments
                .label
                .map_or_else(|| rules::sentence(&words), str::to_owned),
            icon: arguments.icon.map(str::to_owned),
            group: arguments.group.map(str::to_owned),
            access,
            template: Some(if lists {
                Template::List
            } else if arguments.form.is_some() {
                Template::Form
            } else if is_row {
                Template::Detail
            } else {
                Template::Plain
            }),
            layout,
            title: None,
            vibe: None,
            // A table takes the room there is, and so do panels.
            frame: if lists || !arguments.panels.is_empty() {
                Table::from_iter([("width".to_owned(), text("wide"))])
            } else {
                Table::new()
            },
            regions: Regions::from([("main".to_owned(), begun(arguments, &path))]),
            path,
            list: arguments.list.clone(),
            form: arguments.form.clone(),
            members: arguments.members.clone(),
            panels: arguments.panels.clone(),
            shows: arguments.shows.clone(),
            called: arguments.called.map(str::to_owned),
            for_guests: arguments.for_guests,
        };
        let problems = spec.problems();
        if problems.is_empty() {
            Ok(spec)
        } else {
            Err(problems)
        }
    }

    /// The spec with what the draft whose hash is `stamp` became.
    fn drafted(self, rebuilt: &Rebuilt, stamp: String) -> Self {
        let text = |text: &str| Value::String(text.to_owned());
        let mut frame = Table::new();
        if let Some(about) = &rebuilt.about {
            frame.insert("about".to_owned(), text(about));
        }
        if rebuilt.is_centered {
            frame.insert("align".to_owned(), text("center"));
        }
        if let Some(width) = rebuilt.width {
            frame.insert("width".to_owned(), text(width));
        }
        let regions = [("actions", &rebuilt.actions), ("main", &rebuilt.main)]
            .into_iter()
            .filter(|(_, all)| !all.is_empty())
            .map(|(name, all)| (name.to_owned(), all.iter().map(placed).collect()))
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

    /// The recipe that writes the page.
    const fn recipe(&self) -> &'static str {
        match (&self.list, &self.form, &self.members) {
            (Some(_), _, _) => "list",
            (None, Some(_), _) => "form",
            (None, None, Some(_)) => "members",
            (None, None, None) if !self.panels.is_empty() => "dashboard",
            (None, None, None) => "page",
        }
    }

    /// The handler's module and the spec's file stem: the name in snake
    /// case.
    fn file(&self) -> String {
        rules::snake(&self.name)
    }

    /// The template's file stem: the name in kebab case.
    fn kebab(&self) -> String {
        self.file().replace('_', "-")
    }

    /// The page's template, as the spec at `at` composes it.
    ///
    /// # Errors
    ///
    /// What [`compose::file`] returns.
    fn composed(&self, root: &Path, at: &str, library: &Library) -> Result<Made, Error> {
        let recipe = catalog::recipe(self.recipe())?;
        let text = match engine::read(&root.join(at))? {
            // A page made again from its draft has a new spec.
            Some(text) if toml::from_str::<Self>(&text).is_ok_and(|held| held == *self) => text,
            _ => self.text(),
        };
        // A row's page called by its row is titled so, unless it says another title.
        let label = Value::String(if self.called.is_some() {
            "{row.called}".to_owned()
        } else {
            self.label.clone()
        });
        let composed = Composed {
            template: self.template.unwrap_or(Template::Plain),
            layout: self.layout.as_deref(),
            title: self.title.as_ref().unwrap_or(&label),
            frame: &self.frame,
            regions: &self.regions,
        };
        let target = Target {
            command: &format!("ignibyte make:{}", recipe.id),
            recipe: &recipe.id,
            path: render::path(
                &recipe,
                &recipe.output("page")?.path,
                &[("kebab", &self.kebab())],
            )?,
            route: Some(&row::route(&self.path)),
        };
        compose::file(root, at, &text, &composed, target, library)
    }

    /// Where its layout leads home, when its `[frame]` says.
    fn home(&self) -> Option<String> {
        self.frame
            .get("home")
            .and_then(Value::as_str)
            .map(str::to_owned)
    }

    /// The spec's text, as its command writes it.
    fn text(&self) -> String {
        let word = |text: &String| Value::String(text.clone());
        let mut out = format!(
            "name = {}\npath = {}\nlabel = {}\n",
            entity::quote(&self.name),
            entity::quote(&self.path),
            entity::quote(&self.label)
        );
        out.push_str(&line("icon", self.icon.as_ref().map(word).as_ref()));
        out.push_str(&line("group", self.group.as_ref().map(word).as_ref()));
        out.push_str(&format!("access = {}\n", self.access));
        let template = self
            .template
            .map(|one| Value::String(one.name().to_owned()));
        out.push_str(&line("template", template.as_ref()));
        out.push_str(&line("layout", self.layout.as_ref().map(word).as_ref()));
        out.push_str(&line("title", self.title.as_ref()));
        out.push_str(&line("vibe", self.vibe.as_ref().map(word).as_ref()));
        out.push_str(&row::shows_text(&self.shows));
        out.push_str(&line("called", self.called.as_ref().map(word).as_ref()));
        if self.for_guests {
            out.push_str("for_guests = true\n");
        }
        if !self.frame.is_empty() {
            out.push_str("\n[frame]\n");
            for (key, value) in &self.frame {
                out.push_str(&line(key, Some(value)));
            }
        }
        out.push_str(&compose::written(&self.regions));
        out.extend(self.list.as_ref().map(|list| list.text("list")));
        out.extend(self.form.as_ref().map(Form::text));
        out.extend(self.members.as_ref().map(|list| list.text("members")));
        out.push_str(&dashboard::text(&self.panels));
        out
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
        } else if TAKEN.contains(&self.kebab().as_str()) {
            out.push(format!("`{}` is a page of the shell's", self.name));
        }
        out.extend(unplaced(&self.path));
        if !rules::is_label(&self.label) {
            out.push(format!(
                "the label `{}` is not one: letters, digits, spaces and `-`",
                self.label
            ));
        }
        out.extend(entity::nav_problems(
            self.icon.as_deref(),
            self.group.as_deref(),
        ));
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
            !self.panels.is_empty(),
        ];
        if tables.iter().filter(|has| **has).count() > 1 {
            out.push(
                "it has more than one of `[list]`, `[form]`, `[members]` and `[[panels]]`; a page \
                 has one"
                    .to_owned(),
            );
        }
        out.extend(dashboard::own_problems(
            &self.panels,
            self.regions.values().flatten(),
        ));
        if let Some(form) = &self.form {
            out.extend(form.problems(&self.name));
        }
        out
    }
}

/// Why no page is at `path`; none when one may be.
pub(crate) fn unaddressed(path: &str) -> Option<String> {
    let segment = |text: &str| {
        !text.is_empty()
            && text
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    };
    let is_path = path
        .strip_prefix('/')
        .is_some_and(|rest| rest.split('/').all(segment));
    (!is_path).then(|| {
        format!(
            "the path `{path}` is not one a page has: `/` then segments of lower-case letters, \
             digits and `-`, with no parameter"
        )
    })
}

/// Why no page is at `path`, which may have one parameter, `{entity}` or
/// `{entity:field}`; none when one may be.
fn unplaced(path: &str) -> Option<String> {
    let parameters = path
        .split('/')
        .filter(|segment| segment.contains(['{', '}']));
    // The parameter is judged by itself; the rest as any page's path.
    let plain: Vec<&str> = path
        .split('/')
        .map(|segment| {
            if row::Parameter::segment(segment).is_some() {
                "row"
            } else {
                segment
            }
        })
        .collect();
    let fits = parameters.count() <= 1 && unaddressed(&plain.join("/")).is_none();
    (!fits).then(|| {
        format!(
            "the path `{path}` is not one a page has: `/` then segments of lower-case letters, \
             digits and `-`, and one parameter at most, `{{entity}}` or `{{entity:field}}`"
        )
    })
}

/// Why `path` is free for no page: the shell has it, or it is under the table of
/// one of the entities `all`.
fn claimed(path: &str, all: &[Listed<'_>]) -> Option<String> {
    let first = path.split('/').nth(1).unwrap_or_default();
    let own = row::Parameter::of(path).is_some_and(|parameter| {
        all.iter().any(|(_, entity)| {
            entity.table == first && rules::snake(&entity.name) == parameter.entity
        })
    });
    if SHELL.contains(&path) {
        Some(format!("the path `{path}` is the shell's"))
    } else if !own && all.iter().any(|(_, entity)| entity.table == first) {
        Some(format!(
            "the path `{path}` is under `/{first}`, an entity's table and its crud's paths"
        ))
    } else {
        None
    }
}

/// Why `path` is free for no action of the app at `root`, whose entities are
/// `all`, one line each: what [`claimed`] says, and a page that has it.
///
/// # Errors
///
/// [`Error::Specs`] naming each page that is refused.
pub(crate) fn taken(root: &Path, path: &str, all: &[Listed<'_>]) -> Result<Vec<String>, Error> {
    let pages: Vec<(String, Spec)> = record::load(root, SPECS, SUFFIX)?;
    let mut out: Vec<String> = claimed(path, all).into_iter().collect();
    let held = pages.iter().filter(|(_, spec)| spec.path == path);
    out.extend(held.map(|(at, _)| format!("the path `{path}` is {at}'s")));
    Ok(out)
}

/// A component of a draft, as a page's spec has it.
fn placed(from: &Placed) -> Block {
    let props = from
        .props
        .iter()
        .map(|(name, given)| (name.as_str(), value(given)))
        .collect();
    let block = Block::new(&from.component, props).holding(from.holds.iter().map(placed).collect());
    Block {
        text: from.text.clone(),
        ..block
    }
}

/// What a prop of a draft's component is `given`, as a spec has it.
fn value(given: &Given) -> Value {
    match given {
        Given::Text(text) => Value::String(text.clone()),
        Given::Number(number) => Value::Integer(*number),
        Given::Flag(flag) => Value::Boolean(*flag),
        Given::List(all) => Value::Array(all.iter().map(value).collect()),
        Given::Named(all) => Value::Table(
            all.iter()
                .map(|(name, given)| (name.clone(), value(given)))
                .collect(),
        ),
    }
}

/// What the page at `path` begins with, in its region `main`.
fn begun(arguments: &Arguments<'_>, path: &str) -> Vec<Block> {
    let text = |text: &str| Value::String(text.to_owned());
    let list = || {
        let mut props = vec![("list", compose::from("list")), ("path", text(path))];
        props.extend(arguments.item.as_deref().map(|item| ("item", text(item))));
        props.push(("empty", text("There is nothing here yet.")));
        Block::new("ListView", props)
    };
    let form = |submit: &str, cancel: Option<&str>| {
        let mut props = vec![
            ("form", compose::from("form")),
            ("action", text(path)),
            ("submit", text(submit)),
        ];
        props.extend(cancel.map(|to| ("cancel", text(to))));
        Block::new("FormView", props)
    };
    if arguments.list.is_some() {
        vec![list()]
    } else if arguments.form.is_some() {
        vec![form("Send", Some("/"))]
    } else if !arguments.panels.is_empty() {
        dashboard::begun(&arguments.panels)
    } else if row::Parameter::of(path).is_some() {
        vec![Block::new(
            "DetailView",
            vec![("row", compose::from("row"))],
        )]
    } else if arguments.members.is_some() {
        let props = vec![
            ("list", compose::from("list")),
            ("path", text(path)),
            ("item", text(path)),
            ("empty", text("There is nothing here yet.")),
        ];
        vec![
            Block::new("ListView", props),
            Block::new("Heading", vec![("text", text("Add someone"))]),
            form("Add", None),
        ]
    } else {
        vec![Block::new("Card", Vec::new()).holding(vec![
            Block::new("Text", vec![("tone", text("muted"))]).saying("Nothing is here yet."),
        ])]
    }
}

/// The line giving `key` the value `value`; nothing for none.
fn line(key: &str, value: Option<&Value>) -> String {
    value
        .map(|value| compose::line(key, value))
        .unwrap_or_default()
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
    let spec = Spec::from_arguments(arguments).map_err(Error::Specs)?;
    absent(root, &spec)?;
    let first = spec.members.is_some();
    let mut plan = joined(root, spec, all, &library::shelf(root)?)?;
    if first {
        plan.extend(members::migration(root, arguments.at, &mut None)?);
        plan.extend(members::following(root, all)?);
    }
    engine::apply(root, &icons::with(root, plan)?, mode)
}

/// The app's own page named `name`, as `make:page` was given it: the path of
/// its spec, its template's stem, and whether it lists the app's members.
/// `None` when the app has no page of its own by that name, as for a crud's
/// page or the shell's.
///
/// # Errors
///
/// What [`record::load`] returns.
pub(crate) fn own(root: &Path, name: &str) -> Result<Option<(String, String, bool)>, Error> {
    let at = format!("{SPECS}/{}{SUFFIX}", rules::snake(name));
    let pages: Vec<(String, Spec)> = record::load(root, SPECS, SUFFIX)?;
    Ok(pages
        .into_iter()
        .find(|(path, _)| *path == at)
        .map(|(path, spec)| (path, spec.kebab(), spec.members.is_some())))
}

/// A dashboard, as an export reads it.
#[derive(Clone, Debug)]
pub(crate) struct Dashboard {
    /// Its page's name, as its file has it: `dashboard`.
    pub(crate) file: String,
    /// Its path.
    pub(crate) path: String,
    /// Who may open it.
    pub(crate) access: Access,
    /// Its panels' names, in their order.
    pub(crate) panels: Vec<String>,
    /// Whether one of them counts the rows of who opens it alone.
    pub(crate) owned: bool,
}

/// Each of the app's dashboards.
///
/// # Errors
///
/// What [`record::load`] and [`entity::specs`] return.
pub(crate) fn dashboards(root: &Path) -> Result<Vec<Dashboard>, Error> {
    let pages: Vec<(String, Spec)> = record::load(root, SPECS, SUFFIX)?;
    let specs = entity::specs(root)?;
    let all: Vec<Listed<'_>> = specs
        .iter()
        .map(|(path, spec)| (path.as_str(), spec))
        .collect();
    Ok(pages
        .into_iter()
        .filter(|(_, spec)| !spec.panels.is_empty())
        .map(|(_, spec)| Dashboard {
            file: spec.file(),
            owned: dashboard::is_owned(&spec.panels, &all),
            panels: dashboard::names(&spec.panels),
            path: spec.path,
            access: spec.access,
        })
        .collect())
}

/// A page that was made from a draft, and is held to it.
#[derive(Clone, Debug)]
pub(crate) struct Drafted {
    /// Its name.
    pub(crate) name: String,
    /// Its path.
    pub(crate) path: String,
    /// Who may open it.
    pub(crate) access: Access,
    /// The draft's SHA-256.
    pub(crate) stamp: String,
}

/// Each page that was made from a draft and is held to it.
///
/// # Errors
///
/// What [`record::load`] returns.
pub(crate) fn drafted(root: &Path) -> Result<Vec<Drafted>, Error> {
    let pages: Vec<(String, Spec)> = record::load(root, SPECS, SUFFIX)?;
    Ok(pages
        .into_iter()
        .filter_map(|(_, spec)| {
            Some(Drafted {
                name: spec.name,
                path: spec.path,
                access: spec.access,
                stamp: spec.vibe?,
            })
        })
        .collect())
}

/// `ignibyte make:page --vibe`: the page `arguments` describe, made from its
/// draft. A page made from an earlier one is made again: its spec keeps its
/// path, its access and its link, and its handler and its components stay as
/// the app has them.
///
/// # Errors
///
/// What [`make`] returns, and what [`vibe::taken`] does.
pub(crate) fn rebuilt(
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
    let own = library::drafted(root, &rebuilt.own, arguments.name)?;
    let mut planned = shell::library(root)?;
    planned.extend(own.iter().cloned());
    let library = library::shelved(root, &planned)?;
    let mut plan = if let Some((at, spec)) = before {
        let remade = spec.clone().drafted(&rebuilt, stamp);
        if remade == spec {
            return Err(Error::Refused(format!(
                "`{at}` is what this very draft makes; change the draft, and this makes the page \
                 again"
            )));
        }
        let mut plan = joined(root, remade, all, &library)?;
        // The draft is what the spec is written from, this time too.
        for planned in plan.iter_mut().filter(|planned| planned.path == at) {
            planned.kind = Kind::Generated;
        }
        plan
    } else {
        let label = arguments
            .label
            .or(Some(rebuilt.title.as_str()).filter(|title| rules::is_label(title)));
        let spec = Spec::from_arguments(&Arguments {
            label,
            item: None,
            list: None,
            form: None,
            members: None,
            panels: Vec::new(),
            shows: Vec::new(),
            ..*arguments
        })
        .map_err(Error::Specs)?
        .drafted(&rebuilt, stamp);
        absent(root, &spec)?;
        record::absent(root, &format!("make:page {} --vibe", arguments.name), &own)?;
        joined(root, spec, all, &library)?
    };
    let mut kept = Vec::new();
    let parts = own
        .iter()
        .filter(|one| one.path.starts_with(library::VIEWS));
    for planned in parts {
        if engine::read(&root.join(&planned.path))?.is_some() {
            kept.push(format!(
                "kept {}; remove it to have it made again from the draft",
                planned.path
            ));
        }
    }
    plan.extend(own);
    let mut lines = engine::apply(root, &icons::with(root, plan)?, mode)?;
    lines.extend(kept);
    lines.extend(vibe::told(&vibe::path(arguments.name), &rebuilt.lost));
    Ok(lines)
}

/// Everything written for the app's pages, with `spec` among them.
///
/// # Errors
///
/// [`Error::Specs`] naming each page that cannot be.
fn joined(
    root: &Path,
    spec: Spec,
    all: &[Listed<'_>],
    library: &Library,
) -> Result<Vec<Planned>, Error> {
    let mut pages: Vec<(String, Spec)> = record::load(root, SPECS, SUFFIX)?;
    pages.retain(|(_, other)| other.name != spec.name);
    // The new page is last, so a path two pages want is refused as its.
    pages.push((format!("{SPECS}/{}{SUFFIX}", spec.file()), spec));
    let refused = refused(&pages, all, &Known::read(root)?);
    if !refused.is_empty() {
        return Err(Error::Specs(refused));
    }
    pages.sort_by(|(left, _), (right, _)| left.cmp(right));
    let cruds = crud::current(root, all)?;
    plan(root, &pages, all, &cruds, library)
}

/// Refuses when a file of `spec`'s page is there.
fn absent(root: &Path, spec: &Spec) -> Result<(), Error> {
    let recipe = catalog::recipe(spec.recipe())?;
    let (file, kebab) = (spec.file(), spec.kebab());
    let names = [("file", file.as_str()), ("kebab", kebab.as_str())];
    for id in ["spec", "handler", "page"] {
        let path = render::path(&recipe, &recipe.output(id)?.path, &names)?;
        if engine::read(&root.join(&path))?.is_some() {
            return Err(Error::Refused(format!(
                "`{path}` exists, which `make:{} {}` would write; choose another name",
                recipe.id, spec.name
            )));
        }
    }
    Ok(())
}

/// Refuses when a page of the app's can no longer be beside the entities `all`,
/// as one whose path the crud of a new one would want.
///
/// # Errors
///
/// [`Error::Specs`] naming each such page.
pub(crate) fn clear(root: &Path, all: &[Listed<'_>]) -> Result<(), Error> {
    let pages: Vec<(String, Spec)> = record::load(root, SPECS, SUFFIX)?;
    let refused = refused(&pages, all, &Known::read(root)?);
    if refused.is_empty() {
        Ok(())
    } else {
        Err(Error::Specs(refused))
    }
}

/// What `regenerate` writes for the pages: the whole plan of every spec in
/// `pages/`, with the shell's nav and layouts, which are of the app's `cruds` too. `all`
/// are its entities.
///
/// # Errors
///
/// [`Error::Specs`] naming each spec that is refused.
pub(crate) fn beside(
    root: &Path,
    all: &[Listed<'_>],
    cruds: &Cruds,
) -> Result<Vec<Planned>, Error> {
    if !shell::present(root)? {
        return Ok(Vec::new());
    }
    let pages: Vec<(String, Spec)> = record::load(root, SPECS, SUFFIX)?;
    let refused = refused(&pages, all, &Known::read(root)?);
    if !refused.is_empty() {
        return Err(Error::Specs(refused));
    }
    plan(root, &pages, all, cruds, &library::shelf(root)?)
}

/// The address under which the app's row page for anyone of `entity` is,
/// by the row's id: `/notices` of `/notices/{announcement}`; none when the app
/// has no such page.
///
/// # Errors
///
/// [`Error::Io`] when a page's spec cannot be read, and [`Error::Specs`] when
/// one is refused.
pub(crate) fn opened(root: &Path, entity: &str) -> Result<Option<String>, Error> {
    Ok(opened_page(root, entity)?.map(|(under, _)| under))
}

/// The same, with the page's module under `src/rows/`: `("/cars", "car")`.
///
/// # Errors
///
/// [`Error::Io`] when a page's spec cannot be read, and [`Error::Specs`] when
/// one is refused.
pub(crate) fn opened_page(root: &Path, entity: &str) -> Result<Option<(String, String)>, Error> {
    let pages: Vec<(String, Spec)> = record::load(root, SPECS, SUFFIX)?;
    let entity = rules::snake(entity);
    Ok(pages.iter().find_map(|(_, spec)| {
        let parameter = row::Parameter::of(&spec.path)?;
        let under = spec.path.strip_suffix(&format!("/{{{entity}}}"))?;
        (spec.access == Access::Anyone && parameter.entity == entity && parameter.field.is_none())
            .then(|| (under.to_owned(), spec.file()))
    }))
}

/// The routes of the app's own pages: each is shown at its path, and one with a
/// form is posted to it.
///
/// # Errors
///
/// [`Error::Specs`] naming each spec that is refused.
pub(crate) fn served(root: &Path) -> Result<Vec<Served>, Error> {
    let pages: Vec<(String, Spec)> = record::load(root, SPECS, SUFFIX)?;
    let specs = entity::specs(root)?;
    let all: Vec<Listed<'_>> = specs
        .iter()
        .map(|(path, spec)| (path.as_str(), spec))
        .collect();
    let mut out = Vec::new();
    for (_, spec) in &pages {
        let route = |method: &'static str, function: &str| Served {
            method,
            handler: format!("{}::{function}", spec.file()),
            page: Some(spec.kebab()),
            action: None,
            files: None,
            feed: None,
            choices: None,
            roles: spec.access.roles().to_vec(),
            uri: row::route(&spec.path),
        };
        out.push(route("GET", "show"));
        let given = row::view(&spec.path, &spec.access, &spec.shows, &all, &[]);
        for field in given.map(|view| view.files).unwrap_or_default() {
            out.push(Served {
                uri: format!("{}/{field}/{{name}}", row::route(&spec.path)),
                files: Some(field.clone()),
                ..route("GET", &format!("{field}_file"))
            });
        }
        if spec.form.is_some() || spec.members.is_some() {
            out.push(route("POST", "submit"));
        }
        if spec.members.is_some() {
            let member = format!("{}/member", spec.kebab());
            let path = row::route(&spec.path);
            let routes = [
                ("GET", "", "member"),
                ("PUT", "/off", "off"),
                ("PUT", "/on", "on"),
                ("PUT", "/role", "role"),
            ];
            for (method, rest, function) in routes {
                out.push(Served {
                    uri: format!("{path}/{{id}}{rest}"),
                    page: Some(member.clone()),
                    ..route(method, function)
                });
            }
        }
    }
    if pages.iter().any(|(_, spec)| spec.members.is_some()) {
        out.extend(members::served());
    }
    Ok(out)
}

/// The path of each of the app's own pages as its spec has it, which names a row by
/// its entity: `/cars/{vehicle:slug}`.
///
/// # Errors
///
/// [`Error::Specs`] naming each spec that is refused.
pub(crate) fn paths(root: &Path) -> Result<Vec<String>, Error> {
    let pages: Vec<(String, Spec)> = record::load(root, SPECS, SUFFIX)?;
    Ok(pages.into_iter().map(|(_, spec)| spec.path).collect())
}

/// The app's own pages a scenario may open by their path alone: each with its
/// name and its path, which names no row.
///
/// # Errors
///
/// [`Error::Specs`] naming each spec that is refused.
pub(crate) fn openable(root: &Path) -> Result<Vec<(String, String)>, Error> {
    let pages: Vec<(String, Spec)> = record::load(root, SPECS, SUFFIX)?;
    Ok(pages
        .into_iter()
        .filter(|(_, spec)| !spec.path.contains('{'))
        .map(|(_, spec)| (spec.name, spec.path))
        .collect())
}

/// A member's page of the members page `page`, whose template is under `kebab`:
/// its spec, and the template it composes.
///
/// # Errors
///
/// What [`compose::fixed`] returns.
fn member(
    root: &Path,
    recipe: &Recipe,
    page: &Page,
    kebab: &str,
    library: &Library,
) -> Result<(Planned, Made), Error> {
    /// What the spec's template is given: the members page's name, and its
    /// template's.
    #[derive(Serialize)]
    struct Named<'page> {
        name: &'page str,
        kebab: &'page str,
    }
    let paths = [("file", page.file.as_str()), ("kebab", kebab)];
    let named = Named {
        name: &page.name,
        kebab,
    };
    let spec = outputs::rendered(recipe, recipe.output("member-spec")?, &paths, &named)?;
    let target = Target {
        command: "ignibyte make:members",
        recipe: &recipe.id,
        path: render::path(recipe, &recipe.output("member-page")?.path, &paths)?,
        route: Some(&format!("{}/{{id}}", page.path)),
    };
    let made = compose::fixed(root, &spec, target, library)?;
    Ok((spec, made))
}

/// Each members page of the app at `root`: the first segment of its path,
/// and its spec's path.
///
/// # Errors
///
/// What [`record::load`] returns.
pub(crate) fn members(root: &Path) -> Result<Vec<(String, String)>, Error> {
    let pages: Vec<(String, Spec)> = record::load(root, SPECS, SUFFIX)?;
    let found = pages
        .into_iter()
        .filter(|(_, spec)| spec.members.is_some())
        .map(|(at, spec)| (spec.path.trim_start_matches('/').to_owned(), at));
    Ok(found.collect())
}

/// Whether the app at `root` has a members page.
///
/// # Errors
///
/// What [`record::load`] returns.
pub(crate) fn has_members(root: &Path) -> Result<bool, Error> {
    let pages: Vec<(String, Spec)> = record::load(root, SPECS, SUFFIX)?;
    Ok(pages.iter().any(|(_, spec)| spec.members.is_some()))
}

/// The entities the live panels of the app's dashboards read.
///
/// # Errors
///
/// What [`record::load`] returns.
pub(crate) fn watched(root: &Path) -> Result<Vec<String>, Error> {
    let pages: Vec<(String, Spec)> = record::load(root, SPECS, SUFFIX)?;
    Ok(pages
        .iter()
        .flat_map(|(_, spec)| dashboard::live(&spec.panels))
        .collect())
}

/// A page of the app's that is about one row, as the audit opens it.
#[derive(Debug)]
pub(crate) struct Rowed {
    /// Its template's name: `parcel-label`.
    pub(crate) page: String,
    /// The parameter of its path.
    pub(crate) parameter: row::Parameter,
    /// Its layout, when it names one.
    pub(crate) layout: Option<String>,
}

/// Each page of the app at `root` that is about one row.
///
/// # Errors
///
/// What [`record::load`] returns.
pub(crate) fn rowed(root: &Path) -> Result<Vec<Rowed>, Error> {
    let pages: Vec<(String, Spec)> = record::load(root, SPECS, SUFFIX)?;
    Ok(pages
        .into_iter()
        .filter_map(|(_, spec)| {
            Some(Rowed {
                page: spec.kebab(),
                parameter: row::Parameter::of(&spec.path)?,
                layout: spec.layout,
            })
        })
        .collect())
}

/// The path and the name of the page a guest who opens `/` is sent to in the app at
/// `root`; none when no page is the guests' home.
///
/// # Errors
///
/// What [`record::load`] returns.
pub(crate) fn guests(root: &Path) -> Result<Option<(String, String)>, Error> {
    let pages: Vec<(String, Spec)> = record::load(root, SPECS, SUFFIX)?;
    let home = pages.into_iter().find(|(_, spec)| spec.for_guests);
    Ok(home.map(|(_, spec)| (spec.path.clone(), spec.kebab())))
}

/// What else the app has that a page names, or must keep clear of.
struct Known {
    /// Its roles.
    roles: Vec<String>,
    /// Its checks.
    checks: Vec<part::Check>,
    /// The path of each action that is on no row, with its spec's.
    actions: Vec<(String, String)>,
    /// The entities with a crud.
    cruds: Vec<String>,
}

impl Known {
    /// That of the app at `root`.
    fn read(root: &Path) -> Result<Self, Error> {
        Ok(Self {
            roles: role::names(root)?,
            checks: part::checks(root)?,
            actions: action::paths(root)?,
            cruds: {
                let specs = entity::specs(root)?;
                let all: Vec<Listed<'_>> = specs
                    .iter()
                    .map(|(path, spec)| (path.as_str(), spec))
                    .collect();
                crud::with(root, &all)?
                    .iter()
                    .map(|(_, spec)| spec.name.clone())
                    .collect()
            },
        })
    }
}

/// Why a page of `pages` cannot be, in an app with the entities `all` and what
/// is `known` of it, one line each: the shell has its path, the path is
/// under an entity's table, an action or an earlier page has it, it is for no role of the
/// app's, its form names a check there is none of, or its list is refused.
fn refused(pages: &[(String, Spec)], all: &[Listed<'_>], known: &Known) -> Vec<String> {
    let Known {
        roles,
        checks,
        actions,
        cruds,
    } = known;
    let mut out = Vec::new();
    for (nth, (at, spec)) in pages.iter().enumerate() {
        let unknown = spec.access.problems("access", roles);
        out.extend(unknown.into_iter().map(|line| format!("{at}: {line}")));
        let path = &spec.path;
        out.extend(claimed(path, all).map(|line| format!("{at}: {line}")));
        let earlier = pages
            .iter()
            .take(nth)
            .find(|(_, other)| other.path == *path)
            .map(|(other, _)| other);
        let acted = actions.iter().find(|(held, _)| held == path);
        if let Some(other) = earlier.or(acted.map(|(_, other)| other)) {
            out.push(format!("{at}: the path `{path}` is {other}'s"));
        }
        let rows = row::problems(
            path,
            &spec.access,
            spec.layout.as_deref(),
            &spec.shows,
            all,
            cruds,
        );
        out.extend(rows.into_iter().map(|line| format!("{at}: {line}")));
        if let Some(called) = &spec.called {
            let uncalled = row::uncalled(called, path, &spec.access, &spec.shows, all);
            out.extend(uncalled.into_iter().map(|line| format!("{at}: {line}")));
        }
        out.extend(unwelcoming(pages, nth).map(|line| format!("{at}: {line}")));
        if let Some(form) = &spec.form {
            let unknown = form.unchecked(checks);
            out.extend(unknown.into_iter().map(|line| format!("{at}: {line}")));
        }
        let mut lists = Vec::new();
        if let Some(list) = &spec.list {
            lists.extend(list.problems(&spec.access, all));
            lists.extend(list.strangers(all, roles));
        }
        if let Some(list) = &spec.members {
            lists.extend(members::problems(list, &spec.access));
        }
        lists.extend(dashboard::problems(&spec.panels, &spec.access, all, roles));
        out.extend(lists.into_iter().map(|line| format!("{at}: {line}")));
    }
    out
}

/// Why the `nth` of `pages` cannot be the guests' home: it is not for anyone,
/// its path names a row, or an earlier page is.
fn unwelcoming(pages: &[(String, Spec)], nth: usize) -> Option<String> {
    let (_, spec) = pages.get(nth)?;
    if !spec.for_guests {
        return None;
    }
    let earlier = pages.iter().take(nth).find(|(_, one)| one.for_guests);
    if let Some((other, _)) = earlier {
        Some(format!(
            "`for_guests` is {other}'s too; one page is where a guest who opens `/` is sent"
        ))
    } else if spec.access != Access::Anyone {
        Some("`for_guests` is a page for anyone's, `access = \"anyone\"`".to_owned())
    } else if spec.path.contains('{') {
        Some("`for_guests` is a page's whose path names no row".to_owned())
    } else {
        None
    }
}

/// Everything the recipe writes for `pages`, and the shell's nav and layouts
/// with them. `all` are the app's entities.
///
/// # Errors
///
/// [`Error::Specs`] naming each page that cannot be composed.
fn plan(
    root: &Path,
    pages: &[(String, Spec)],
    all: &[Listed<'_>],
    cruds: &Cruds,
    library: &Library,
) -> Result<Vec<Planned>, Error> {
    let mut out = Vec::new();
    let mut shown = Vec::new();
    let mut framed = cruds.framed.clone();
    let mut links = cruds.links.clone();
    let mut problems = Vec::new();
    let publicly = action::publicly(root)?;
    for (at, spec) in pages {
        let recipe = catalog::recipe(spec.recipe())?;
        let page = Page {
            name: spec.name.clone(),
            file: spec.file(),
            view: format!("pages.{}", spec.kebab()),
            path: row::route(&spec.path),
            spec: at.clone(),
            signed: spec.access != Access::Anyone,
            named: spec.access.rust(),
            form: if spec.members.is_some() {
                Some(Posted::Members)
            } else {
                spec.form.is_some().then_some(Posted::Form)
            },
            files: row::view(&spec.path, &spec.access, &spec.shows, all, &[])
                .map(|view| view.files)
                .unwrap_or_default(),
        };
        out.push(Planned {
            path: at.clone(),
            kind: recipe.output("spec")?.kind,
            recipe: recipe.id.clone(),
            text: spec.text(),
            region: None,
            anchor: None,
        });
        let offers = export::offered(root, &spec.file())?;
        out.extend(halves(&recipe, spec, &page, all, &publicly, offers)?);
        if spec.members.is_some() {
            let (spec, made) = member(root, &recipe, &page, &spec.kebab(), library)?;
            out.extend([spec, made.planned]);
        }
        let made = match spec.composed(root, at, library) {
            Ok(made) => made,
            // Each refused page is named, not the first alone.
            Err(Error::Specs(reasons)) => {
                problems.extend(reasons);
                continue;
            }
            Err(error) => return Err(error),
        };
        out.push(made.planned);
        framed.extend(made.layout.map(|layout| Framed {
            view: page.view.clone(),
            layout,
            path: Some(page.path.clone()),
            home: spec.home(),
        }));
        // A page for anyone has no link, nor has a row's page.
        if page.signed && row::Parameter::of(&spec.path).is_none() {
            links.push(Link {
                label: spec.label.clone(),
                href: spec.path.clone(),
                icon: spec.icon.clone(),
                group: spec.group.clone(),
                access: spec.access.clone(),
            });
        }
        shown.push(page);
    }
    if !problems.is_empty() {
        return Err(Error::Specs(problems));
    }
    if pages.iter().any(|(_, spec)| spec.members.is_some()) {
        let (planned, invited) = members::shared(root, library)?;
        out.extend(planned);
        framed.extend(invited);
    }
    framed.extend(shell::framed(root, library)?);
    framed.extend(action::framed(root, library)?);
    framed.extend(inbox::framed(root, library)?);
    links.extend(inbox::link(root)?);
    let guests = pages
        .iter()
        .find(|(_, spec)| spec.for_guests)
        .map(|(_, spec)| spec.path.as_str());
    out.extend(frame::plan(&links, &framed, library, guests)?);
    // With the last one gone, what declared them is rewritten empty.
    let routes = catalog::recipe("page")?;
    let routes = &routes.output("routes")?.path;
    if !shown.is_empty() || engine::read(&root.join(routes))?.is_some() {
        out.extend(listing(&shown)?);
    }
    out.extend(modules(root, pages)?);
    Ok(out)
}

/// The handler of `page`, whose spec is `spec`, and its generated half, when it
/// has one. `publicly` are the entities an action for anyone is on, which a
/// row's page for anyone offers, and `offers` the exports a dashboard offers.
fn halves(
    recipe: &Recipe,
    spec: &Spec,
    page: &Page,
    all: &[Listed<'_>],
    publicly: &[String],
    offers: Vec<export::Offered>,
) -> Result<Vec<Planned>, Error> {
    let list = spec.list.as_ref();
    if let Some(view) = list.and_then(|list| list.view(page, &spec.access, all)) {
        written(recipe, &["handler", "half"], page, &view)
    } else if let Some(form) = &spec.form {
        written(recipe, &["handler", "half"], page, &form.view(page))
    } else if let Some(view) = spec
        .members
        .as_ref()
        .and_then(|list| members::view(list, page))
    {
        written(recipe, &["handler", "half"], page, &view)
    } else if let Some(view) = dashboard::view(&spec.panels, page, all, offers) {
        written(recipe, &["handler", "half"], page, &view)
    } else if let Some(row) = row::view(&spec.path, &spec.access, &spec.shows, all, publicly) {
        written(
            recipe,
            &["handler", "half"],
            page,
            &Handed {
                page,
                row: Some(row.called(spec.called.as_deref())),
            },
        )
    } else {
        written(recipe, &["handler"], page, &Handed { page, row: None })
    }
}

/// What a page's handler and a row's half are given.
#[derive(Debug, Serialize)]
struct Handed<'page> {
    /// The page.
    #[serde(flatten)]
    page: &'page Page,
    /// The row it is about, when it is about one.
    row: Option<row::View>,
}

/// The `outputs` of `recipe` for `page`, whose templates are given `view`.
fn written(
    recipe: &Recipe,
    outputs: &[&str],
    page: &Page,
    view: &impl Serialize,
) -> Result<Vec<Planned>, Error> {
    let names = [("file", page.file.as_str())];
    outputs
        .iter()
        .map(|id| outputs::rendered(recipe, recipe.output(id)?, &names, view))
        .collect()
}

/// What declares the generated halves of `pages`: a module for the lists, the
/// forms and the members, each where there is one or was.
fn modules(root: &Path, pages: &[(String, Spec)]) -> Result<Vec<Planned>, Error> {
    let mut out = Vec::new();
    for id in ["list", "form", "members", "dashboard"] {
        let recipe = catalog::recipe(id)?;
        let module = recipe.output("module")?;
        let files: Vec<String> = pages
            .iter()
            .filter(|(_, spec)| spec.recipe() == id)
            .map(|(_, spec)| spec.file())
            .collect();
        // With the last one gone, the module is rewritten empty.
        if files.is_empty() && engine::read(&root.join(&module.path))?.is_none() {
            continue;
        }
        let halves = Halves { files: &files };
        out.push(outputs::rendered(&recipe, module, &[], &halves)?);
        out.push(outputs::planned(&recipe, recipe.output("module-wire")?)?);
        for shared in recipe
            .outputs
            .iter()
            .filter(|output| SHARED.contains(&output.id.as_str()))
        {
            out.push(outputs::planned(&recipe, shared)?);
        }
    }
    let recipe = catalog::recipe("page")?;
    let module = recipe.output("module")?;
    let files: Vec<String> = pages
        .iter()
        .filter(|(_, spec)| row::Parameter::of(&spec.path).is_some())
        .map(|(_, spec)| spec.file())
        .collect();
    if !files.is_empty() || engine::read(&root.join(&module.path))?.is_some() {
        out.push(outputs::rendered(
            &recipe,
            module,
            &[],
            &Halves { files: &files },
        )?);
        out.push(outputs::planned(&recipe, recipe.output("module-wire")?)?);
    }
    Ok(out)
}

/// What declares the pages `shown`, and the lines that call it.
fn listing(shown: &[Page]) -> Result<Vec<Planned>, Error> {
    let recipe = catalog::recipe("page")?;
    let files: Vec<&str> = shown.iter().map(|page| page.file.as_str()).collect();
    let (signed, open): (Vec<&Page>, Vec<&Page>) = shown.iter().partition(|page| page.signed);
    let rows = open.iter().any(|page| !page.files.is_empty());
    let mut out = vec![outputs::rendered(
        &recipe,
        recipe.output("routes")?,
        &[],
        &Routes {
            open,
            only: signed.iter().any(|page| page.named.is_some()),
            members: shown.iter().any(|page| page.form == Some(Posted::Members)),
            rows,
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
    for id in ["routes-module", "routes-wire"] {
        out.push(outputs::planned(&recipe, recipe.output(id)?)?);
    }
    Ok(out)
}

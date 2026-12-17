//! The `page` recipe: `ignibyte make:page <Name>` gives the app a page of
//! its own. The page's spec and its handler are seams; its template is composed
//! from the spec, and the routes and the nav's links are generated from every
//! spec in `pages/`.

use std::path::Path;

use serde::{Deserialize, Serialize};
use toml::Table;
use toml::Value;

use crate::catalog;
use crate::compose;
use crate::compose::Block;
use crate::compose::Composed;
use crate::compose::Library;
use crate::compose::Made;
use crate::compose::Regions;
use crate::compose::Target;
use crate::compose::Template;
use crate::engine::{self, Mode, Planned};
use crate::entity;
use crate::error::Error;
use crate::frame;
use crate::frame::Framed;
use crate::frame::Link;
use crate::icons;
use crate::library;
use crate::outputs;
use crate::record::{self, Record};
use crate::render;
use crate::role;
use crate::role::Access;
use crate::rules;
use crate::shell;
use crate::surface::Served;

/// The folder the specs are in.
const SPECS: &str = "pages";

/// What a spec's file name ends in.
const SUFFIX: &str = ".page.toml";

/// The paths the shell's own routes have.
const SHELL: [&str; 3] = ["/sign-in", "/sign-out", "/account"];

/// The templates of the shell's own pages, which no other page may have.
const TAKEN: [&str; 4] = ["account", "error", "sign-in", "welcome"];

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
    /// The layout's other props.
    #[serde(default)]
    frame: Table,
    /// The components of each region.
    #[serde(default)]
    regions: Regions,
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
}

/// What the templates are given for one page.
#[derive(Clone, Debug, Serialize)]
struct Page {
    /// The page, in Pascal case.
    name: String,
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
        let words = rules::snake(arguments.name);
        let text = |text: &str| Value::String(text.to_owned());
        let begun = Block::new("Card", Vec::new()).holding(vec![
            Block::new("Text", vec![("tone", text("muted"))]).saying("Nothing is here yet."),
        ]);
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
            access: arguments.access.map_or(Access::User, Access::parse),
            template: Some(Template::Plain),
            layout: None,
            title: None,
            frame: Table::new(),
            regions: Regions::from([("main".to_owned(), vec![begun])]),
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
        let recipe = catalog::recipe("page")?;
        let text = engine::read(&root.join(at))?.unwrap_or_else(|| self.text());
        let label = Value::String(self.label.clone());
        let composed = Composed {
            layout: self.layout.as_deref(),
            title: self.title.as_ref().unwrap_or(&label),
            frame: &self.frame,
            regions: &self.regions,
        };
        let target = Target {
            command: "ignibyte make:page",
            recipe: &recipe.id,
            path: render::path(
                &recipe,
                &recipe.output("page")?.path,
                &[("kebab", &self.kebab())],
            )?,
            route: Some(&self.path),
        };
        compose::file(root, at, &text, &composed, target, library)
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
        if !self.frame.is_empty() {
            out.push_str("\n[frame]\n");
            for (key, value) in &self.frame {
                out.push_str(&line(key, Some(value)));
            }
        }
        out.push_str(&compose::written(&self.regions));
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
        out.extend(entity::nav_problems(
            self.icon.as_deref(),
            self.group.as_deref(),
        ));
        if self.template.is_none() {
            out.push(
                "it names no `template`, so nothing composes its page; give it `plain`, and its \
                 components as `[[regions.main]]`"
                    .to_owned(),
            );
        }
        out
    }
}

/// The line giving `key` the value `value`; nothing for none.
fn line(key: &str, value: Option<&Value>) -> String {
    value
        .map(|value| format!("{key} = {}\n", compose::toml(value)))
        .unwrap_or_default()
}

/// `ignibyte make:page`: the page `arguments` describe.
///
/// # Errors
///
/// [`Error::Refused`] when the app has no shell or a file the page would
/// write exists; [`Error::Specs`] when the arguments are not a page or its
/// path is taken; and what [`engine::apply`] returns.
pub(crate) fn make(
    root: &Path,
    arguments: &Arguments<'_>,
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
    let mut pages: Vec<(String, Spec)> = record::load(root, SPECS, SUFFIX)?;
    // The new page is last, so a path two pages want is refused as its.
    pages.push((format!("{SPECS}/{}{SUFFIX}", spec.file()), spec));
    let refused = refused(&pages, &tables(root)?, &role::names(root)?);
    if !refused.is_empty() {
        return Err(Error::Specs(refused));
    }
    pages.sort_by(|(left, _), (right, _)| left.cmp(right));
    let plan = plan(root, &pages, &library::shelf(root)?)?;
    engine::apply(root, &icons::with(root, plan)?, mode)
}

/// Refuses when a file of `spec`'s page is there.
fn absent(root: &Path, spec: &Spec) -> Result<(), Error> {
    let recipe = catalog::recipe("page")?;
    let (file, kebab) = (spec.file(), spec.kebab());
    let names = [("file", file.as_str()), ("kebab", kebab.as_str())];
    for id in ["spec", "handler", "page"] {
        let path = render::path(&recipe, &recipe.output(id)?.path, &names)?;
        if engine::read(&root.join(&path))?.is_some() {
            return Err(Error::Refused(format!(
                "`{path}` exists, which `make:page {}` would write; choose another name",
                spec.name
            )));
        }
    }
    Ok(())
}

/// The tables of the app's entities, whose cruds have the paths under them.
fn tables(root: &Path) -> Result<Vec<String>, Error> {
    Ok(entity::specs(root)?
        .into_iter()
        .map(|(_, spec)| spec.table)
        .collect())
}

/// Refuses when a page of the app's has a path the crud of one of `tables`
/// would want.
///
/// # Errors
///
/// [`Error::Specs`] naming each such page.
pub(crate) fn clear(root: &Path, tables: &[String]) -> Result<(), Error> {
    let pages: Vec<(String, Spec)> = record::load(root, SPECS, SUFFIX)?;
    let refused = refused(&pages, tables, &role::names(root)?);
    if refused.is_empty() {
        Ok(())
    } else {
        Err(Error::Specs(refused))
    }
}

/// What `regenerate` writes for the pages: the whole plan of every spec in
/// `pages/`, and in an app without one the shell's nav and layouts alone.
///
/// # Errors
///
/// [`Error::Specs`] naming each spec that is refused.
pub(crate) fn current(root: &Path) -> Result<Vec<Planned>, Error> {
    if !shell::present(root)? {
        return Ok(Vec::new());
    }
    let pages: Vec<(String, Spec)> = record::load(root, SPECS, SUFFIX)?;
    let refused = refused(&pages, &tables(root)?, &role::names(root)?);
    if !refused.is_empty() {
        return Err(Error::Specs(refused));
    }
    plan(root, &pages, &library::shelf(root)?)
}

/// The routes of the app's own pages, each shown at its path.
///
/// # Errors
///
/// [`Error::Specs`] naming each spec that is refused.
pub(crate) fn served(root: &Path) -> Result<Vec<Served>, Error> {
    let pages: Vec<(String, Spec)> = record::load(root, SPECS, SUFFIX)?;
    Ok(pages
        .into_iter()
        .map(|(_, spec)| Served {
            method: "GET",
            handler: format!("{}::show", spec.file()),
            page: spec.kebab(),
            roles: spec.access.roles().to_vec(),
            uri: spec.path,
        })
        .collect())
}

/// Why a page of `pages` cannot be, in an app whose entities have the `tables`
/// and which has the `roles`, one line each: the shell has its path, the path is
/// under an entity's table, an earlier page has it, or it is for no role of the
/// app's.
fn refused(pages: &[(String, Spec)], tables: &[String], roles: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for (nth, (at, spec)) in pages.iter().enumerate() {
        let unknown = spec.access.problems("access", roles);
        out.extend(unknown.into_iter().map(|line| format!("{at}: {line}")));
        let path = &spec.path;
        let first = path.split('/').nth(1).unwrap_or_default();
        if SHELL.contains(&path.as_str()) {
            out.push(format!("{at}: the path `{path}` is the shell's"));
        } else if tables.iter().any(|table| table == first) {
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
    }
    out
}

/// Everything the recipe writes for `pages`, and the shell's nav and layouts
/// with them.
///
/// # Errors
///
/// [`Error::Specs`] naming each page that cannot be composed.
fn plan(root: &Path, pages: &[(String, Spec)], library: &Library) -> Result<Vec<Planned>, Error> {
    let recipe = catalog::recipe("page")?;
    let mut out = Vec::new();
    let mut shown = Vec::new();
    let mut framed = Vec::new();
    let mut links = Vec::new();
    for (at, spec) in pages {
        let page = Page {
            name: spec.name.clone(),
            file: spec.file(),
            view: format!("pages.{}", spec.kebab()),
            path: spec.path.clone(),
            spec: at.clone(),
            signed: spec.access != Access::Anyone,
            named: spec.access.rust(),
        };
        out.push(Planned {
            path: at.clone(),
            kind: recipe.output("spec")?.kind,
            recipe: recipe.id.clone(),
            text: spec.text(),
            region: None,
            anchor: None,
        });
        let names = [("file", page.file.as_str())];
        let handler = recipe.output("handler")?;
        out.push(outputs::rendered(&recipe, handler, &names, &page)?);
        let made = spec.composed(root, at, library)?;
        out.push(made.planned);
        framed.extend(made.layout.map(|layout| Framed {
            view: page.view.clone(),
            layout,
        }));
        // A page for anyone has no link.
        if page.signed {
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
    framed.extend(shell::framed(root, library)?);
    out.extend(frame::plan(&links, &framed, library)?);
    // With the last page gone, what declared them is rewritten empty.
    let routes = recipe.output("routes")?;
    if !shown.is_empty() || engine::read(&root.join(&routes.path))?.is_some() {
        out.extend(listing(&shown)?);
    }
    Ok(out)
}

/// What declares the pages `shown`, and the lines that call it.
fn listing(shown: &[Page]) -> Result<Vec<Planned>, Error> {
    let recipe = catalog::recipe("page")?;
    let files: Vec<&str> = shown.iter().map(|page| page.file.as_str()).collect();
    let (signed, open): (Vec<&Page>, Vec<&Page>) = shown.iter().partition(|page| page.signed);
    let mut out = vec![outputs::rendered(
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
    for id in ["routes-module", "routes-wire"] {
        out.push(outputs::planned(&recipe, recipe.output(id)?)?);
    }
    Ok(out)
}

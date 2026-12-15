//! The `page` recipe: `ignibyte make:page <Name>` gives the app a page of
//! its own. The page's spec, its handler and its React page are seams; the
//! routes and the nav's links are generated from every spec in `pages/`.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::catalog::{self, Recipe};
use crate::crud;
use crate::engine::{self, Mode, Planned};
use crate::error::Error;
use crate::render;
use crate::rules;
use crate::shell;

/// The folder the specs are in.
const SPECS: &str = "pages";

/// What a spec's file name ends in.
const SUFFIX: &str = ".page.toml";

/// The paths the shell's own routes have.
const SHELL: [&str; 3] = ["/sign-in", "/sign-out", "/account"];

/// One page of the app's own.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Spec {
    /// The React component, in Pascal case.
    name: String,
    /// The path the page answers at.
    path: String,
    /// The text of the page's link in the nav.
    label: String,
    /// Who may open the page.
    access: Access,
}

/// Who may open a page.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Access {
    /// A signed-in user; a guest is sent to sign in.
    User,
    /// Anyone, signed in or not.
    Anyone,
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
    /// `--access`.
    pub(crate) access: Option<&'given str>,
}

/// What the templates are given for one page.
#[derive(Debug, Serialize)]
struct Page {
    /// The React component.
    name: String,
    /// The handler's module.
    file: String,
    /// The path.
    path: String,
    /// The title and the nav link's text.
    label: String,
    /// The spec's path in the app.
    spec: String,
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
}

impl Spec {
    /// The spec `make:page`'s arguments describe.
    ///
    /// # Errors
    ///
    /// One line for an `--access` that is not one, and each of what
    /// [`Spec::problems`] finds.
    fn from_arguments(arguments: &Arguments<'_>) -> Result<Self, Vec<String>> {
        let access = match arguments.access {
            None | Some("user") => Access::User,
            Some("anyone") => Access::Anyone,
            Some(other) => {
                return Err(vec![format!(
                    "--access {other}: who may open a page is `user` or `anyone`"
                )]);
            }
        };
        let words = rules::snake(arguments.name);
        let spec = Self {
            name: arguments.name.to_owned(),
            path: arguments
                .path
                .map_or_else(|| format!("/{}", words.replace('_', "-")), str::to_owned),
            label: arguments
                .label
                .map_or_else(|| sentence(&words), str::to_owned),
            access,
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
        let plain = |c: char| c.is_ascii_alphanumeric() || c == ' ' || c == '-';
        if self.label.trim().is_empty() || !self.label.chars().all(plain) {
            out.push(format!(
                "the label `{}` is not one: letters, digits, spaces and `-`",
                self.label
            ));
        }
        out
    }

    /// The spec's text, as `make:page` writes it.
    fn text(&self) -> String {
        format!(
            "name = \"{}\"\npath = \"{}\"\nlabel = \"{}\"\naccess = \"{}\"\n",
            self.name,
            self.path,
            self.label,
            match self.access {
                Access::User => "user",
                Access::Anyone => "anyone",
            }
        )
    }
}

/// `words`, in snake case, as a sentence: `sales_report` is `Sales report`.
fn sentence(words: &str) -> String {
    let spaced = words.replace('_', " ");
    let mut chars = spaced.chars();
    chars
        .next()
        .map(|first| first.to_ascii_uppercase().to_string() + chars.as_str())
        .unwrap_or_default()
}

/// `ignibyte make:page`: the page `arguments` describe. `tables` are the
/// app's entities' tables.
///
/// # Errors
///
/// [`Error::Refused`] when the app has no shell or a file the page would
/// write exists; [`Error::Specs`] when the arguments are not a page or its
/// path is taken; and what [`engine::apply`] returns.
pub(crate) fn make(
    root: &Path,
    arguments: &Arguments<'_>,
    tables: &[String],
    mode: Mode,
) -> Result<Vec<String>, Error> {
    let recipe = catalog::recipe("page")?;
    if !shell::present(root)? {
        return Err(Error::Refused(
            "the app has no shell, which a page stands in; run `ignibyte make:shell` first"
                .to_owned(),
        ));
    }
    let spec = Spec::from_arguments(arguments).map_err(Error::Specs)?;
    let names = [("file", spec.file()), ("name", spec.name.clone())];
    let names: Vec<(&str, &str)> = names
        .iter()
        .map(|(key, value)| (*key, value.as_str()))
        .collect();
    for id in ["spec", "handler", "page"] {
        let path = render::path(&recipe, &recipe.output(id)?.path, &names)?;
        if engine::read(&root.join(&path))?.is_some() {
            return Err(Error::Refused(format!(
                "`{path}` exists, which `make:page {}` would write; choose another name",
                spec.name
            )));
        }
    }
    let mut pages = load(root)?;
    // The new page is last, so a path two pages want is refused as its.
    pages.push((format!("{SPECS}/{}{SUFFIX}", spec.file()), spec));
    let refused = taken(&pages, tables);
    if !refused.is_empty() {
        return Err(Error::Specs(refused));
    }
    pages.sort_by(|(left, _), (right, _)| left.cmp(right));
    engine::apply(root, &plan(&recipe, &pages, tables)?, mode)
}

/// What `regenerate` writes for the pages: the whole plan of every spec in
/// `pages/`, and nothing when there is none.
///
/// # Errors
///
/// [`Error::Specs`] naming each spec that is refused.
pub(crate) fn current(root: &Path, tables: &[String]) -> Result<Vec<Planned>, Error> {
    let pages = load(root)?;
    if pages.is_empty() {
        return Ok(Vec::new());
    }
    plan(&catalog::recipe("page")?, &pages, tables)
}

/// Every spec in `pages/` with its path, in path order.
///
/// # Errors
///
/// [`Error::Specs`] naming every spec that is not the format, is not a
/// page, or whose file is not its name.
fn load(root: &Path) -> Result<Vec<(String, Spec)>, Error> {
    let mut out = Vec::new();
    let mut problems = Vec::new();
    for stem in engine::stems(&root.join(SPECS), SUFFIX)? {
        let path = format!("{SPECS}/{stem}{SUFFIX}");
        let text = engine::read(&root.join(&path))?.unwrap_or_default();
        let spec: Spec = match toml::from_str(&text) {
            Ok(spec) => spec,
            Err(error) => {
                problems.push(format!("{path}: {}", error.message()));
                continue;
            }
        };
        let found = spec.problems();
        if found.is_empty() && spec.file() != stem {
            problems.push(format!(
                "{path}: `name` is `{}`, whose spec is `{SPECS}/{}{SUFFIX}`",
                spec.name,
                spec.file()
            ));
        }
        problems.extend(found.into_iter().map(|line| format!("{path}: {line}")));
        out.push((path, spec));
    }
    if problems.is_empty() {
        Ok(out)
    } else {
        Err(Error::Specs(problems))
    }
}

/// Why a page of `pages` cannot have its path, one line each: the shell
/// has it, it is under an entity's table, or an earlier page has it.
fn taken(pages: &[(String, Spec)], tables: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for (nth, (at, spec)) in pages.iter().enumerate() {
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

/// Everything the recipe writes for `pages`.
///
/// # Errors
///
/// [`Error::Specs`] naming each page whose path is taken.
fn plan(
    recipe: &Recipe,
    pages: &[(String, Spec)],
    tables: &[String],
) -> Result<Vec<Planned>, Error> {
    let refused = taken(pages, tables);
    if !refused.is_empty() {
        return Err(Error::Specs(refused));
    }
    let mut out = Vec::new();
    let mut modules = String::new();
    let mut shown = Vec::new();
    for (at, spec) in pages {
        let page = Page {
            name: spec.name.clone(),
            file: spec.file(),
            path: spec.path.clone(),
            label: spec.label.clone(),
            spec: at.clone(),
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
        for id in ["handler", "page"] {
            out.push(crud::rendered(recipe, recipe.output(id)?, &names, &page)?);
        }
        modules.push_str(&format!("pub mod {};\n", page.file));
        shown.push((spec.access, page));
    }
    let of = |access: Access| -> Vec<&Page> {
        shown
            .iter()
            .filter(|(given, _)| *given == access)
            .map(|(_, page)| page)
            .collect()
    };
    let handlers: Vec<&str> = shown.iter().map(|(_, page)| page.file.as_str()).collect();
    out.push(crud::rendered(
        recipe,
        recipe.output("routes")?,
        &[],
        &Routes {
            open: of(Access::Anyone),
            signed: of(Access::User),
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
    for id in ["routes-module", "routes-wire", "nav-wire"] {
        out.push(shell::planned(recipe, recipe.output(id)?)?);
    }
    Ok(out)
}

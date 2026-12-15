//! The `page` recipe: `ignibyte make:page <Name>` gives the app a page of
//! its own. The page's spec, its handler and its React page are seams; the
//! routes and the nav's links are generated from every spec in `pages/`.
//!
//! A spec may hold a list or a form (`make:list`, `make:form`). Such a page
//! is written by that recipe's templates, and is a page in all else.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::catalog;
use crate::catalog::Kind;
use crate::crud::{self, Listed};
use crate::engine::{self, Mode, Planned};
use crate::error::Error;
use crate::form::Form;
use crate::library;
use crate::list::List;
use crate::record::{self, Record};
use crate::render;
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
    /// Who may open the page.
    access: Access,
    /// The hash of the draft it was made from, when it was: its likeness is
    /// held to that draft until the line is taken out.
    vibe: Option<String>,
    /// The list it shows, when `make:list` made it.
    list: Option<List>,
    /// The form it shows, when `make:form` made it.
    form: Option<Form>,
}

/// Who may open a page.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Access {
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
    /// `--vibe`: whether the page is made from its draft.
    pub(crate) vibe: bool,
    /// The list of `make:list`.
    pub(crate) list: Option<List>,
    /// The form of `make:form`.
    pub(crate) form: Option<Form>,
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
    /// The spec's path in the app.
    spec: String,
    /// Whether it is for a signed-in user.
    signed: bool,
    /// Whether it has a form, which is posted to its path.
    form: bool,
}

/// What the template of the lists' or the forms' module is given.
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
                .map_or_else(|| rules::sentence(&words), str::to_owned),
            access,
            vibe: None,
            list: arguments.list.clone(),
            form: arguments.form.clone(),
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
        match (&self.list, &self.form) {
            (Some(_), _) => "list",
            (None, Some(_)) => "form",
            (None, None) => "page",
        }
    }

    /// The spec's text, as its command writes it.
    fn text(&self) -> String {
        format!(
            "name = \"{}\"\npath = \"{}\"\nlabel = \"{}\"\naccess = \"{}\"\n{}{}{}",
            self.name,
            self.path,
            self.label,
            match self.access {
                Access::User => "user",
                Access::Anyone => "anyone",
            },
            self.vibe
                .as_ref()
                .map(|hash| format!("vibe = \"{hash}\"\n"))
                .unwrap_or_default(),
            self.list.as_ref().map(List::text).unwrap_or_default(),
            self.form.as_ref().map(Form::text).unwrap_or_default()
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
        if !is_label(&self.label) {
            out.push(format!(
                "the label `{}` is not one: letters, digits, spaces and `-`",
                self.label
            ));
        }
        if self.list.is_some() && self.form.is_some() {
            out.push("it has both a `[list]` and a `[form]`; a page has one".to_owned());
        }
        if let Some(form) = &self.form {
            out.extend(form.problems(&self.name));
        }
        out
    }
}

/// Whether `text` may be a nav link's.
fn is_label(text: &str) -> bool {
    let plain = |c: char| c.is_ascii_alphanumeric() || c == ' ' || c == '-';
    !text.trim().is_empty() && text.chars().all(plain)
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

/// `ignibyte make:page`, `make:list` and `make:form`: the page `arguments`
/// describe. `all` are the app's entities.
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
    let plan = joined(root, spec, all)?;
    engine::apply(root, &plan, mode)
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
    let mut plan = if let Some((at, spec)) = before {
        absent(root, &spec, &["page"])?;
        let text = engine::read(&root.join(&at))?.unwrap_or_default();
        let held = spec.vibe.clone().unwrap_or_default();
        let mut plan = given(root, all, &crud::with(root, all)?)?;
        for planned in plan.iter_mut().filter(|planned| planned.path == at) {
            planned.kind = Kind::Generated;
            planned.text = text.replace(&held, &stamp);
        }
        plan.extend(parts);
        plan
    } else {
        let label = arguments
            .label
            .or(rebuilt.title.as_deref().filter(|title| is_label(title)));
        let mut spec = Spec::from_arguments(&Arguments {
            label,
            list: None,
            form: None,
            ..*arguments
        })
        .map_err(Error::Specs)?;
        spec.vibe = Some(stamp);
        absent(root, &spec, &["spec", "handler", "page"])?;
        record::absent(
            root,
            &format!("make:page {} --vibe", arguments.name),
            &parts,
        )?;
        let mut plan = joined(root, spec, all)?;
        plan.extend(parts);
        plan
    };
    let page = format!("resources/js/pages/{}.tsx", arguments.name);
    for planned in plan.iter_mut().filter(|planned| planned.path == page) {
        planned.text.clone_from(&rebuilt.page);
    }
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
fn joined(root: &Path, spec: Spec, all: &[Listed<'_>]) -> Result<Vec<Planned>, Error> {
    let mut pages: Vec<(String, Spec)> = record::load(root, SPECS, SUFFIX)?;
    // The new page is last, so a path two pages want is refused as its.
    pages.push((format!("{SPECS}/{}{SUFFIX}", spec.file()), spec));
    let refused = refused(&pages, all);
    if !refused.is_empty() {
        return Err(Error::Specs(refused));
    }
    pages.sort_by(|(left, _), (right, _)| left.cmp(right));
    plan(&pages, all, &crud::with(root, all)?)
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
        };
        out.push(route("GET", "show"));
        if spec.form.is_some() {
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
    let mut out = plan(&pages, all, cruds)?;
    // Where the last list, form or page is gone, what declared them is
    // rewritten empty.
    for id in ["list", "form", "page"] {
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
/// halves of the lists or the forms among them, and the lines that call it.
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
/// an earlier page has it, or its list is refused.
fn refused(pages: &[(String, Spec)], all: &[Listed<'_>]) -> Vec<String> {
    let mut out = Vec::new();
    for (nth, (at, spec)) in pages.iter().enumerate() {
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
        if let Some(list) = &spec.list {
            let problems = list.problems(spec.access, all);
            out.extend(problems.into_iter().map(|line| format!("{at}: {line}")));
        }
    }
    out
}

/// Everything the three recipes write for `pages`, given the app's entities
/// `all` and those of them with a crud.
///
/// # Errors
///
/// [`Error::Specs`] naming each page that cannot be.
fn plan(
    pages: &[(String, Spec)],
    all: &[Listed<'_>],
    cruds: &[Listed<'_>],
) -> Result<Vec<Planned>, Error> {
    let refused = refused(pages, all);
    if !refused.is_empty() {
        return Err(Error::Specs(refused));
    }
    let mut out = Vec::new();
    let mut shown = Vec::new();
    let (mut lists, mut forms) = (Vec::new(), Vec::new());
    for (at, spec) in pages {
        let recipe = catalog::recipe(spec.recipe())?;
        let page = Page {
            name: spec.name.clone(),
            file: spec.file(),
            path: spec.path.clone(),
            label: spec.label.clone(),
            spec: at.clone(),
            signed: spec.access == Access::User,
            form: spec.form.is_some(),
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
            .and_then(|list| list.view(&page, all, cruds));
        let form = spec.form.as_ref().map(|form| form.view(&page));
        let own: &[&str] = if list.is_some() || form.is_some() {
            &["handler", "page", "half", "fields"]
        } else {
            &["handler", "page"]
        };
        for id in own {
            let output = recipe.output(id)?;
            out.push(match (&list, &form) {
                (Some(view), _) => crud::rendered(&recipe, output, &names, view)?,
                (None, Some(view)) => crud::rendered(&recipe, output, &names, view)?,
                (None, None) => crud::rendered(&recipe, output, &names, &page)?,
            });
        }
        if list.is_some() {
            lists.push(page.clone());
        } else if form.is_some() {
            forms.push(page.clone());
        }
        shown.push(page);
    }
    for (id, pages) in [("list", &lists), ("form", &forms), ("page", &shown)] {
        if !pages.is_empty() {
            out.extend(listing(id, pages)?);
        }
    }
    Ok(out)
}

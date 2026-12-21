//! The helpers of a scenario's steps, `tests/product/pages.ts`, written from
//! what the app has: a crud's create, edit and delete, an action on a row, and
//! a page of its own. A scenario imports them and writes only what is its own.

use std::collections::BTreeSet;
use std::path::Path;

use serde::Serialize;

use crate::action;
use crate::catalog;
use crate::crud;
use crate::crud::Listed;
use crate::engine;
use crate::engine::Mode;
use crate::engine::Planned;
use crate::entity;
use crate::error::Error;
use crate::module;
use crate::outputs;
use crate::page;
use crate::product;
use crate::rules;

/// The output of the product recipe that holds the helpers.
const OUTPUT: &str = "pages";

/// Words of TypeScript a function may not be named.
const RESERVED: [&str; 12] = [
    "delete", "new", "return", "export", "import", "default", "switch", "void", "function",
    "class", "const", "let",
];

/// What the template is given.
#[derive(Debug, Serialize)]
struct View {
    /// Each crud's helpers.
    cruds: Vec<Crud>,
    /// Each action's on a row.
    actions: Vec<Act>,
    /// Each page's of the app's own.
    pages: Vec<Opened>,
}

/// A crud, as its helpers do it.
#[derive(Debug, Serialize)]
struct Crud {
    /// Its model: `Task`.
    model: String,
    /// A row of it, inside a sentence: `task`.
    lower: String,
    /// The path of its list: `/tasks`.
    list: String,
    /// What its create form's button says, as a TypeScript string; none when its
    /// spec says nothing the helper can read.
    create: Option<String>,
    /// The same of its edit form.
    edit: Option<String>,
}

/// An action on a row, as its helper runs it.
#[derive(Debug, Serialize)]
struct Act {
    /// The helper: `sendParcel`.
    function: String,
    /// What it does.
    about: String,
    /// What its button or link says, as a TypeScript string.
    label: String,
    /// Whether its link opens a form.
    form: bool,
    /// What its form's button says, as a TypeScript string.
    submit: String,
    /// What its post says when it is done, as a TypeScript string.
    done: String,
}

/// A page of the app's own, as its helper opens it.
#[derive(Debug, Serialize)]
struct Opened {
    /// The helper: `openReports`.
    function: String,
    /// Its name.
    name: String,
    /// Its path, as a TypeScript string.
    path: String,
}

/// What the `submit` of the form of the page spec at `path` says: the first
/// `FormView`'s of its `main`.
fn submit(root: &Path, path: &str) -> Result<Option<String>, Error> {
    let Some(text) = engine::read(&root.join(path))? else {
        return Ok(None);
    };
    let Ok(spec) = text.parse::<toml::Table>() else {
        return Ok(None);
    };
    let main = spec
        .get("regions")
        .and_then(|regions| regions.get("main"))
        .and_then(toml::Value::as_array);
    let said = main.into_iter().flatten().find_map(|one| {
        let is_form = one.get("component").and_then(toml::Value::as_str) == Some("FormView");
        let submit = one.get("props")?.get("submit")?.as_str()?;
        is_form.then(|| submit.to_owned())
    });
    Ok(said)
}

/// `name`, in Pascal case, as a helper's name in lower camel case: one of
/// TypeScript's own words is begun with `run`.
fn function(name: &str) -> String {
    let mut chars = name.chars();
    let first = chars.next().map(|c| c.to_ascii_lowercase());
    let camel: String = first.into_iter().chain(chars).collect();
    if RESERVED.contains(&camel.as_str()) {
        format!("run{name}")
    } else {
        camel
    }
}

/// The helpers' file for the app at `root`.
///
/// # Errors
///
/// What the specs' readers and [`outputs::rendered`] return.
pub(crate) fn planned(root: &Path) -> Result<Planned, Error> {
    let specs = entity::specs(root)?;
    let all: Vec<Listed<'_>> = specs
        .iter()
        .map(|(path, spec)| (path.as_str(), spec))
        .collect();
    let mut taken = BTreeSet::new();
    let mut cruds = Vec::new();
    for (path, spec) in crud::with(root, &all)? {
        if spec.single || !taken.insert(format!("edit{}", spec.name)) {
            continue;
        }
        let within = module::of(path);
        let page =
            |name: &str| module::place(within, &format!("pages/{}/{name}.page.toml", spec.table));
        cruds.push(Crud {
            model: spec.name.clone(),
            lower: spec.file().replace('_', " "),
            list: format!("/{}", spec.table),
            // A crud with no form for a new row has no helper that makes one.
            create: if spec.create {
                submit(root, &page("create"))?.map(|words| rules::literal(&words))
            } else {
                None
            },
            edit: submit(root, &page("edit"))?.map(|words| rules::literal(&words)),
        });
    }
    let mut actions = Vec::new();
    for one in action::offered_on_rows(root)? {
        let name = function(&one.name);
        if !taken.insert(name.clone()) {
            continue;
        }
        let form = format!("pages/actions/{}.page.toml", rules::snake(&one.name));
        let said = submit(root, &form)?.unwrap_or_else(|| one.label.clone());
        actions.push(Act {
            function: name,
            about: one.about.trim_end_matches('.').to_owned(),
            label: rules::literal(&one.label),
            form: one.form,
            submit: rules::literal(&said),
            done: rules::literal(&one.done),
        });
    }
    let mut pages = Vec::new();
    for (name, path) in page::openable(root)? {
        let helper = format!("open{name}");
        if taken.insert(helper.clone()) {
            pages.push(Opened {
                function: helper,
                name,
                path: rules::literal(&path),
            });
        }
    }
    let recipe = catalog::recipe("product")?;
    let view = View {
        cruds,
        actions,
        pages,
    };
    outputs::rendered(&recipe, recipe.output(OUTPUT)?, &[], &view)
}

/// Writes the helpers again once a command has written what they are read from
/// (a crud's page specs, an action, a page), so they need no `regenerate`: the
/// lines it adds to `lines`. An app with no product model has no scenarios, and
/// a dry run has nothing written to read.
///
/// # Errors
///
/// What [`planned`] and [`engine::apply`] return.
pub(crate) fn after(root: &Path, mode: Mode, mut lines: Vec<String>) -> Result<Vec<String>, Error> {
    if mode == Mode::Write && product::read(root)?.is_some() {
        lines.extend(engine::apply(root, &[planned(root)?], mode)?);
    }
    Ok(lines)
}

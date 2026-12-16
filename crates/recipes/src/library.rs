//! The `component` and `layout` recipes: what an app adds to the shell's
//! library. Each has a spec that says what it is for, and a React file
//! that is a seam. A layout's regions are in its spec, and the list of
//! them its markup and the browser suite's census read is generated.

use std::path::Path;

use ignibyte_vibe::Part;
use ignibyte_vibe::Takes;
use serde::{Deserialize, Serialize};

use crate::block;
use crate::catalog;
use crate::catalog::Kind;
use crate::compose::Library;
use crate::crud;
use crate::engine::{self, Mode, Planned};
use crate::entity;
use crate::error::Error;
use crate::record::{self, Record};
use crate::render;
use crate::rules;
use crate::shell;
use crate::surface::Item;

/// The longest name a component, a layout or a region has.
const LONGEST: usize = 30;

/// The region every layout has, which the page's children fill.
const MAIN: &str = "main";

/// The names a region cannot have: the layout's other props, the function
/// that names a region, and the words JavaScript keeps.
const KEPT: &str = "title children region props arguments async await break case catch class const \
                    continue debugger default delete do else enum eval export extends false \
                    finally for function if implements import in instanceof interface let new null \
                    package private protected public return static super switch this throw true \
                    try typeof undefined var void while with yield";

/// A component of the app's own.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Component {
    /// The component, in Pascal case.
    name: String,
    /// One line saying what it is for.
    about: String,
}

/// A layout of the app's own.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Layout {
    /// The layout, in Pascal case, without the word.
    name: String,
    /// One line saying what it is for.
    about: String,
    /// Its regions in order, each `<name>` or `<name>:optional`.
    regions: Vec<String>,
}

/// What the templates are given.
#[derive(Debug, Default, Serialize)]
struct View {
    /// The name: `Focus`.
    name: String,
    /// The name in kebab case: `focus`.
    kebab: String,
    /// What it is for.
    about: String,
    /// The spec's path.
    spec: String,
    /// A layout's regions.
    regions: Vec<Region>,
    /// The line or lines that open a layout's function.
    opening: Vec<String>,
}

/// One region of a layout.
#[derive(Debug, Serialize)]
struct Region {
    /// Its name.
    name: String,
    /// Whether every page must fill it.
    required: bool,
    /// Its element, as the app's formatter lays it out; none for `main`,
    /// which the template holds.
    element: Vec<String>,
}

/// What a name and the line about it are refused for.
pub(crate) fn named(what: &str, name: &str, about: &str) -> Vec<String> {
    let mut out = Vec::new();
    if !rules::is_pascal(name) || name.len() > LONGEST {
        out.push(format!(
            "`{name}` is not a {what}'s name: Pascal case, at most {LONGEST} letters"
        ));
    }
    if about.trim().is_empty() || about.chars().any(char::is_control) || about.contains("*/") {
        out.push(format!(
            "a {what} needs `about`, one line saying what it is for"
        ));
    }
    out
}

impl Record for Component {
    fn name(&self) -> &str {
        &self.name
    }

    fn problems(&self) -> Vec<String> {
        named("component", &self.name, &self.about)
    }
}

impl Layout {
    /// Each region with whether it is required.
    fn regions(&self) -> impl Iterator<Item = (&str, bool)> {
        self.regions
            .iter()
            .map(|given| match given.strip_suffix(":optional") {
                Some(name) => (name, false),
                None => (given.as_str(), true),
            })
    }
}

impl Record for Layout {
    fn name(&self) -> &str {
        &self.name
    }

    fn problems(&self) -> Vec<String> {
        let mut out = named("layout", &self.name, &self.about);
        for (nth, (name, _)) in self.regions().enumerate() {
            let letters = !name.is_empty()
                && name.len() <= LONGEST
                && name.chars().all(|c| c.is_ascii_lowercase());
            if !letters || KEPT.split_whitespace().any(|kept| kept == name) {
                out.push(format!(
                    "`{name}` is not a region's name: one word of lower-case letters, and no \
                     word the layout or JavaScript keeps"
                ));
            } else if self.regions().take(nth).any(|(earlier, _)| earlier == name) {
                out.push(format!("the region `{name}` is given twice"));
            }
        }
        if !self
            .regions()
            .any(|(name, required)| name == MAIN && required)
        {
            out.push(format!(
                "it has no required region `{MAIN}`, which a page's children fill"
            ));
        }
        out
    }
}

/// `ignibyte make:component`: the component `name`, which is for `about`.
///
/// # Errors
///
/// What [`make`] returns.
pub(crate) fn component(
    root: &Path,
    name: &str,
    about: &str,
    mode: Mode,
) -> Result<Vec<String>, Error> {
    let spec = Component {
        name: name.to_owned(),
        about: about.to_owned(),
    };
    make(root, "component", &spec, components, mode)
}

/// `ignibyte make:layout`: the layout `name`, which is for `about` and has
/// `regions`.
///
/// # Errors
///
/// What [`make`] returns.
pub(crate) fn layout(
    root: &Path,
    name: &str,
    about: &str,
    regions: Vec<String>,
    mode: Mode,
) -> Result<Vec<String>, Error> {
    let spec = Layout {
        name: name.to_owned(),
        about: about.to_owned(),
        regions,
    };
    make(root, "layout", &spec, layouts, mode)
}

/// The files of `parts`, each a component a draft declared, lifted as one of
/// the app's. `page` is the page the draft is of.
///
/// # Errors
///
/// [`Error::Specs`] when a part's name is not a component's.
pub(crate) fn lifted(parts: &[Part], page: &str) -> Result<Vec<Planned>, Error> {
    let recipe = catalog::recipe("component")?;
    let mut out = Vec::new();
    for part in parts {
        let spec = Component {
            name: part.name.clone(),
            about: part
                .about
                .clone()
                .unwrap_or_else(|| format!("A part of the page `{page}`, from its draft.")),
        };
        let problems = spec.problems();
        if !problems.is_empty() {
            return Err(Error::Specs(problems));
        }
        let file = rules::snake(&spec.name);
        let path = render::path(&recipe, &recipe.output("spec")?.path, &[("file", &file)])?;
        let mut plan = components(&[(path.clone(), spec)])?;
        for planned in plan.iter_mut().filter(|planned| planned.path != path) {
            planned.text.clone_from(&part.text);
        }
        out.extend(plan);
    }
    Ok(out)
}

/// Writes one `spec` of the recipe `id`, which `plan` plans.
///
/// # Errors
///
/// [`Error::Specs`] when the spec is refused, [`Error::Refused`] when the
/// app has no shell or a file exists, and what [`engine::apply`] returns.
fn make<R: Record + Clone>(
    root: &Path,
    id: &str,
    spec: &R,
    plan: impl Fn(&[(String, R)]) -> Result<Vec<Planned>, Error>,
    mode: Mode,
) -> Result<Vec<String>, Error> {
    if !shell::present(root)? {
        return Err(Error::Refused(format!(
            "the app has no shell, whose library a {id} joins; run `ignibyte make:shell` first"
        )));
    }
    let problems = spec.problems();
    if !problems.is_empty() {
        return Err(Error::Specs(problems));
    }
    let recipe = catalog::recipe(id)?;
    let file = rules::snake(spec.name());
    let path = render::path(&recipe, &recipe.output("spec")?.path, &[("file", &file)])?;
    let plan = plan(&[(path, spec.clone())])?;
    record::absent(root, &format!("make:{id} {}", spec.name()), &plan)?;
    engine::apply(root, &plan, mode)
}

/// What `regenerate` writes for the app's components and layouts.
///
/// # Errors
///
/// [`Error::Specs`] naming each spec that is refused.
pub(crate) fn current(root: &Path) -> Result<Vec<Planned>, Error> {
    let mut out = components(&record::load(root, "components", ".component.toml")?)?;
    out.extend(layouts(&record::load(root, "layouts", ".layout.toml")?)?);
    Ok(out)
}

/// The folders of the components, the shell's and the app's own.
const COMPONENTS: [&str; 2] = ["resources/js/components/ui", "resources/js/components/app"];

/// The folder of the layouts.
const LAYOUTS: &str = "resources/js/layouts";

/// The library a page is composed from: the shell's, each component and
/// layout of the app's own, and those in `new`, which are not written yet.
///
/// # Errors
///
/// What [`shell::library`] returns, and [`Error::Io`] when a file cannot be
/// read.
pub(crate) fn shelf(root: &Path, new: &[Planned]) -> Result<Library, Error> {
    let mut shell = shell::library(root)?;
    shell.extend(new.iter().cloned());
    shelved(root, &shell)
}

/// [`shelf`], of the files `planned` and those the app has beside them.
///
/// # Errors
///
/// [`Error::Io`] when a file cannot be read.
pub(crate) fn shelved(root: &Path, planned: &[Planned]) -> Result<Library, Error> {
    let mut texts: Vec<(String, String)> = Vec::new();
    for planned in planned {
        // A seam is as the app has it.
        let held = if planned.kind == Kind::Seam {
            engine::read(&root.join(&planned.path))?
        } else {
            None
        };
        texts.push((
            planned.path.clone(),
            held.unwrap_or_else(|| planned.text.clone()),
        ));
    }
    for folder in [COMPONENTS[1], LAYOUTS] {
        for stem in engine::stems(&root.join(folder), ".tsx")? {
            let path = format!("{folder}/{stem}.tsx");
            if !texts.iter().any(|(other, _)| *other == path) {
                let text = engine::read(&root.join(&path))?.unwrap_or_default();
                texts.push((path, text));
            }
        }
    }
    let mut out = Library::default();
    // Inertia's link is the one component of a page that no file here has.
    out.components.insert(
        "Link".to_owned(),
        (
            "@inertiajs/react".to_owned(),
            Takes {
                props: [("href".to_owned(), true)].into(),
                open: true,
                ..Takes::default()
            },
        ),
    );
    out.blocks = block::all(root)?;
    out.blocks.sort_by(|(_, left), (_, right)| {
        (left.weight, &left.name).cmp(&(right.weight, &right.name))
    });
    for (_, one) in &out.blocks {
        let module = (block::MODULE.to_owned(), Takes::default());
        out.components.insert(one.component(), module);
    }
    for (path, text) in &texts {
        let Some((folder, stem)) = path
            .strip_suffix(".tsx")
            .and_then(|path| path.rsplit_once('/'))
        else {
            continue;
        };
        let module = format!("@/{}/{stem}", folder.trim_start_matches("resources/js/"));
        if COMPONENTS.contains(&folder) {
            for (name, takes) in ignibyte_vibe::library(text) {
                out.components.insert(name, (module.clone(), takes));
            }
        } else if folder == LAYOUTS {
            for (name, takes) in ignibyte_vibe::library(text) {
                let Some(short) = name.strip_suffix("Layout") else {
                    continue;
                };
                let regions = regions(text);
                out.layouts
                    .insert(short.to_owned(), (module.clone(), takes, regions));
            }
        }
    }
    Ok(out)
}

/// The regions the layout `text` marks, in order.
fn regions(text: &str) -> Vec<String> {
    text.split("data-region={region('")
        .skip(1)
        .filter_map(|rest| rest.split_once('\''))
        .map(|(name, _)| name.to_owned())
        .collect()
}

/// The library as the surface names it: the shell's components and layout,
/// then the app's own.
///
/// # Errors
///
/// What [`current`] returns.
pub(crate) fn items(root: &Path) -> Result<Vec<(&'static str, Item)>, Error> {
    let mut out = Vec::new();
    if shell::present(root)? {
        for output in catalog::recipe("shell")?.outputs {
            let of = |folder: &str| output.path.strip_prefix(folder)?.strip_suffix(".tsx");
            let named = of("resources/js/components/ui/")
                .map(|stem| ("component", stem))
                .or_else(|| of("resources/js/layouts/").map(|stem| ("layout", stem)));
            if let Some((kind, stem)) = named {
                out.push((
                    kind,
                    Item {
                        name: rules::pascal(&stem.replace('-', "_")),
                        about: Some(output.note.clone()),
                        path: output.path.clone(),
                        ..Item::default()
                    },
                ));
            }
        }
    }
    let path = |id: &str, name: &str| {
        let recipe = catalog::recipe(id)?;
        let kebab = rules::snake(name).replace('_', "-");
        render::path(&recipe, &recipe.output(id)?.path, &[("kebab", &kebab)])
    };
    for (_, spec) in record::load::<Component>(root, "components", ".component.toml")? {
        out.push((
            "component",
            Item {
                path: path("component", &spec.name)?,
                name: spec.name,
                about: Some(spec.about),
                ..Item::default()
            },
        ));
    }
    for (_, spec) in record::load::<Layout>(root, "layouts", ".layout.toml")? {
        out.push((
            "layout",
            Item {
                path: path("layout", &spec.name)?,
                name: format!("{}Layout", spec.name),
                about: Some(spec.about),
                regions: spec.regions,
                ..Item::default()
            },
        ));
    }
    Ok(out)
}

/// Everything the `component` recipe writes for `specs`.
fn components(specs: &[(String, Component)]) -> Result<Vec<Planned>, Error> {
    let mut out = Vec::new();
    for (path, spec) in specs {
        let text = format!(
            "name = {}\nabout = {}\n",
            entity::quote(&spec.name),
            entity::quote(&spec.about)
        );
        let view = View {
            name: spec.name.clone(),
            about: spec.about.clone(),
            ..View::default()
        };
        out.extend(written("component", path, text, &["component"], view)?);
    }
    Ok(out)
}

/// Everything the `layout` recipe writes for `specs`.
fn layouts(specs: &[(String, Layout)]) -> Result<Vec<Planned>, Error> {
    let mut out = Vec::new();
    for (path, spec) in specs {
        let text = format!(
            "name = {}\nabout = {}\n{}",
            entity::quote(&spec.name),
            entity::quote(&spec.about),
            entity::array("regions", &spec.regions)
        );
        let view = View {
            name: spec.name.clone(),
            about: spec.about.clone(),
            regions: spec
                .regions()
                .map(|(name, required)| Region {
                    name: name.to_owned(),
                    required,
                    element: element(name, required),
                })
                .collect(),
            opening: opening(spec),
            ..View::default()
        };
        out.extend(written("layout", path, text, &["layout", "regions"], view)?);
    }
    Ok(out)
}

/// The spec at `path`, which is `text`, and the outputs `ids` of the
/// recipe `id`, each rendered with `view`.
fn written(
    id: &str,
    path: &str,
    text: String,
    ids: &[&str],
    view: View,
) -> Result<Vec<Planned>, Error> {
    let recipe = catalog::recipe(id)?;
    let view = View {
        kebab: rules::snake(&view.name).replace('_', "-"),
        spec: path.to_owned(),
        ..view
    };
    let mut out = vec![Planned {
        path: path.to_owned(),
        kind: recipe.output("spec")?.kind,
        recipe: recipe.id.clone(),
        text,
        region: None,
        anchor: None,
    }];
    let names = [("kebab", view.kebab.as_str())];
    for id in ids {
        out.push(crud::rendered(&recipe, recipe.output(id)?, &names, &view)?);
    }
    Ok(out)
}

/// The line that opens the function of the layout `spec`, or its lines when
/// one is too long.
fn opening(spec: &Layout) -> Vec<String> {
    let mut props = vec!["title"];
    props.extend(
        spec.regions()
            .map(|(name, _)| name)
            .filter(|name| *name != MAIN),
    );
    props.push("children");
    let function = format!("export default function {}Layout({{", spec.name);
    let line = format!("{function} {} }}: Props) {{", props.join(", "));
    if line.len() <= rules::TS_WIDTH {
        return vec![line];
    }
    let mut out = vec![function];
    out.extend(props.iter().map(|prop| format!("    {prop},")));
    out.push("}: Props) {".to_owned());
    out
}

/// The markup of the region `name`, a landmark of its own name when there
/// is one, as the app's formatter lays it out in the layout's root.
fn element(name: &str, required: bool) -> Vec<String> {
    if name == MAIN {
        return Vec::new();
    }
    let tag = match name {
        "header" | "nav" | "footer" | "aside" => name,
        _ => "div",
    };
    let label = if name == "nav" {
        " aria-label=\"Main\""
    } else {
        ""
    };
    // A block that its visitor may not see leaves its region with nothing in it.
    let space = if required {
        "px-6 py-3"
    } else {
        "px-6 py-3 empty:hidden"
    };
    let element = [
        format!("<{tag} data-region={{region('{name}')}}{label} className=\"{space}\">"),
        format!("    {{{name}}}"),
        format!("</{tag}>"),
    ];
    if required {
        return element.to_vec();
    }
    let mut out = vec![format!("{{{name} ? (")];
    out.extend(element.iter().map(|line| format!("    {line}")));
    out.push(") : null}".to_owned());
    out
}

//! The `component` and `layout` recipes: what an app adds to the shell's
//! library. Each has a spec that says what it is for, and a template that is a
//! seam and says in its first comment what it may be given.

use std::path::Path;

use ignibyte_vibe::Own;
use ignibyte_views::component;
use ignibyte_views::component::Declaration;
use ignibyte_views::layout;
use ignibyte_views::layout::MAIN;
use serde::Deserialize;
use serde::Serialize;

use crate::action;
use crate::block;
use crate::catalog;
use crate::catalog::Kind;
use crate::compose::APP;
use crate::compose::Library;
use crate::compose::Part;
use crate::engine;
use crate::engine::Mode;
use crate::engine::Planned;
use crate::entity;
use crate::error::Error;
use crate::export;
use crate::outputs;
use crate::record;
use crate::record::Record;
use crate::render;
use crate::rules;
use crate::shell;
use crate::surface::Item;

/// The longest name a region has.
const LONGEST: usize = 30;

/// The names a region cannot have: what a layout's template calls its own.
const KEPT: [&str; 6] = ["body", "frame", "only", "regions", "self", "title"];

/// The folder of the app's templates.
pub(crate) const VIEWS: &str = "resources/views/";

/// The folders of the components a page may have, the shell's and the app's own.
const COMPONENTS: [&str; 3] = ["components/ui", "components/app", "components/calculators"];

/// The folder of the layouts.
const LAYOUTS: &str = "layouts";

/// What a template's file name ends in.
const SUFFIX: &str = ".html";

/// The component whose file the shell writes for the others, and no page has.
const ICONS: &str = "Icons";

/// A component of the app's own.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Component {
    /// The component, in Pascal case.
    name: String,
    /// One line saying what it is for.
    about: String,
}

/// A layout of the app's own. Its regions are its template's.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Layout {
    /// The layout, in Pascal case.
    name: String,
    /// One line saying what it is for.
    about: String,
    /// The regions its template begins with, which the spec does not keep.
    #[serde(skip)]
    regions: Vec<String>,
}

/// What the templates are given.
#[derive(Debug, Default, Serialize)]
struct View {
    /// The name: `SalesTeam`.
    name: String,
    /// The name in kebab case: `sales-team`.
    kebab: String,
    /// The name in snake case: `sales_team`.
    file: String,
    /// What it is for.
    about: String,
    /// The spec's path.
    spec: String,
    /// A layout's regions.
    regions: Vec<Region>,
}

/// What the template of a draft's own component is given.
#[derive(Debug, Serialize)]
struct Drafted<'own> {
    /// Its name in snake case, which is its macro's.
    file: &'own str,
    /// What it is for.
    about: &'own str,
    /// The page whose draft it is from.
    page: &'own str,
    /// Its props, each a text.
    props: &'own [String],
    /// Whether it draws an icon.
    has_icon: bool,
    /// Its markup.
    markup: &'own str,
}

/// One region of a layout.
#[derive(Debug, Serialize)]
struct Region {
    /// Its name.
    name: String,
    /// Whether every page must fill it.
    required: bool,
    /// Its element: a landmark of its name when there is one.
    tag: &'static str,
    /// What the element is called, when there may be more than one of it.
    label: Option<&'static str>,
}

impl Record for Component {
    fn name(&self) -> &str {
        &self.name
    }

    fn problems(&self) -> Vec<String> {
        record::named("component", &self.name, &self.about)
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

    /// What the regions its command is given are refused for.
    fn misregioned(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (nth, (name, _)) in self.regions().enumerate() {
            let is_word = !name.is_empty()
                && name.len() <= LONGEST
                && name.chars().all(|c| c.is_ascii_lowercase());
            if !is_word || KEPT.contains(&name) {
                out.push(format!(
                    "`{name}` is not a region's name: one word of lower-case letters, and none of \
                     `{}`, which the layout's template has for its own",
                    KEPT.join("`, `")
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
                "it has no required region `{MAIN}`, which a page is in"
            ));
        }
        out
    }
}

impl Record for Layout {
    fn name(&self) -> &str {
        &self.name
    }

    fn problems(&self) -> Vec<String> {
        let mut out = record::named("layout", &self.name, &self.about);
        if self.name == APP {
            out.push(format!("`{APP}` is the shell's own layout"));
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
    let held = shell::library(root)?;
    let file = format!(
        "{VIEWS}{}/{}{SUFFIX}",
        COMPONENTS[0],
        rules::snake(name).replace('_', "-")
    );
    if held.iter().any(|one| one.path == file) {
        return Err(Error::Refused(format!(
            "`{name}` is a component of the library's, `{file}`; choose another name"
        )));
    }
    make(root, "component", &spec, components, mode)
}

/// `ignibyte make:layout`: the layout `name`, which is for `about` and has
/// `regions`.
///
/// # Errors
///
/// [`Error::Specs`] for a region that cannot be one, and what [`make`] returns.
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
    let problems = spec.misregioned();
    if !problems.is_empty() {
        return Err(Error::Specs(problems));
    }
    make(root, "layout", &spec, layouts, mode)
}

/// The files of each of `own`, a component a draft has of its own, as one of
/// the app's. `page` is the page the draft is of.
///
/// # Errors
///
/// [`Error::Specs`] when a name is not a component's, or is one of the
/// library's.
pub(crate) fn drafted(root: &Path, own: &[Own], page: &str) -> Result<Vec<Planned>, Error> {
    let library: Vec<String> = shell::library(root)?
        .into_iter()
        .map(|one| one.path)
        .collect();
    let (recipe, vibe) = (catalog::recipe("component")?, catalog::recipe("vibe")?);
    let output = vibe.output("component")?;
    let mut out = Vec::new();
    for one in own {
        let spec = Component {
            name: one.name.clone(),
            about: one
                .about
                .clone()
                .unwrap_or_else(|| format!("A part of the page `{page}`, from its draft.")),
        };
        let mut problems = spec.problems();
        let file = rules::snake(&spec.name);
        let kebab = file.replace('_', "-");
        if library.contains(&format!("{VIEWS}{}/{kebab}{SUFFIX}", COMPONENTS[0])) {
            problems.push(format!(
                "`{}` is a component of the library's; give the draft's another name",
                spec.name
            ));
        }
        if !problems.is_empty() {
            return Err(Error::Specs(problems));
        }
        let path = render::path(&recipe, &recipe.output("spec")?.path, &[("file", &file)])?;
        let view = Drafted {
            file: &file,
            about: &spec.about,
            page,
            props: &one.props,
            has_icon: one.has_icon,
            markup: &one.markup,
        };
        let made = outputs::rendered(&vibe, output, &[("kebab", &kebab)], &view)?;
        let plan = components(&[(path.clone(), spec.clone())])?;
        out.extend(plan.into_iter().filter(|planned| planned.path == path));
        out.push(Planned {
            recipe: recipe.id.clone(),
            ..made
        });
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

/// The library a page is composed from: the shell's, and each component and
/// layout of the app's own.
///
/// # Errors
///
/// What [`shell::library`] and [`shelved`] return.
pub(crate) fn shelf(root: &Path) -> Result<Library, Error> {
    shelved(root, &shell::library(root)?)
}

/// [`shelf`], of the files `planned` and those the app has beside them.
///
/// # Errors
///
/// [`Error::Specs`] for a template that does not say what it may be given so
/// that it is understood, and [`Error::Io`] when a file cannot be read.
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
    for folder in [COMPONENTS[1], COMPONENTS[2], LAYOUTS] {
        for stem in engine::stems(&root.join(VIEWS).join(folder), SUFFIX)? {
            let path = format!("{VIEWS}{folder}/{stem}{SUFFIX}");
            if !texts.iter().any(|(other, _)| *other == path) {
                let text = engine::read(&root.join(&path))?.unwrap_or_default();
                texts.push((path, text));
            }
        }
    }
    let mut blocks = block::placed(root)?;
    blocks.sort_by(|(_, left), (_, right)| {
        (left.weight, &left.name).cmp(&(right.weight, &right.name))
    });
    let specs = entity::specs(root)?;
    let entities: Vec<(&str, &entity::Spec)> = specs
        .iter()
        .map(|(path, spec)| (path.as_str(), spec))
        .collect();
    let mut out = Library {
        blocks,
        acted: action::offered(root, &entities)?,
        exported: export::exported(root)?,
        ..Library::default()
    };
    for (path, text) in &texts {
        let Some((folder, stem)) = path
            .strip_prefix(VIEWS)
            .and_then(|path| path.strip_suffix(SUFFIX))
            .and_then(|path| path.rsplit_once('/'))
        else {
            continue;
        };
        let part = |declared| Part {
            template: format!("{}.{stem}", folder.replace('/', ".")),
            declared,
            marked: layout::regions(text),
        };
        let name = rules::pascal(&stem.replace('-', "_"));
        if COMPONENTS.contains(&folder) && name != ICONS {
            out.components.insert(name, part(said(path, text)?));
        } else if folder == LAYOUTS {
            out.layouts.insert(name, part(said(path, text)?));
        }
    }
    Ok(out)
}

/// What the template at `path`, which is `text`, says it may be given; nothing
/// when it does not say, which the `views` check names.
fn said(path: &str, text: &str) -> Result<Declaration, Error> {
    component::declaration(text)
        .map(Option::unwrap_or_default)
        .map_err(|(line, why)| Error::Specs(vec![format!("{path}:{line}: {why}")]))
}

/// The library as the surface names it: the shell's components and layout,
/// then the app's own.
///
/// # Errors
///
/// What [`shelf`] returns.
pub(crate) fn items(root: &Path) -> Result<Vec<(&'static str, Item)>, Error> {
    if !shell::present(root)? {
        return Ok(Vec::new());
    }
    let library = shelf(root)?;
    let parts = [
        ("component", &library.components),
        ("layout", &library.layouts),
    ];
    Ok(parts
        .into_iter()
        .flat_map(|(kind, parts)| {
            parts.iter().map(move |(name, part)| {
                (
                    kind,
                    Item {
                        name: name.clone(),
                        about: Some(part.declared.about.clone()),
                        fields: part
                            .declared
                            .props
                            .iter()
                            .map(ToString::to_string)
                            .collect(),
                        regions: part
                            .declared
                            .regions
                            .iter()
                            .map(ToString::to_string)
                            .collect(),
                        path: format!("{VIEWS}{}{SUFFIX}", part.template.replace('.', "/")),
                        ..Item::default()
                    },
                )
            })
        })
        .collect())
}

/// Everything the `component` recipe writes for `specs`.
fn components(specs: &[(String, Component)]) -> Result<Vec<Planned>, Error> {
    let mut out = Vec::new();
    for (path, spec) in specs {
        let view = View {
            name: spec.name.clone(),
            about: spec.about.clone(),
            ..View::default()
        };
        out.extend(written("component", path, view)?);
    }
    Ok(out)
}

/// Everything the `layout` recipe writes for `specs`.
fn layouts(specs: &[(String, Layout)]) -> Result<Vec<Planned>, Error> {
    let mut out = Vec::new();
    for (path, spec) in specs {
        let view = View {
            name: spec.name.clone(),
            about: spec.about.clone(),
            regions: spec
                .regions()
                .map(|(name, required)| region(name, required))
                .collect(),
            ..View::default()
        };
        out.extend(written("layout", path, view)?);
    }
    Ok(out)
}

/// The region `name` as the layout's template has it.
fn region(name: &str, required: bool) -> Region {
    let (tag, label) = match name {
        MAIN => ("main", None),
        "header" => ("header", None),
        "footer" => ("footer", None),
        "nav" => ("nav", Some("Main")),
        "aside" => ("aside", Some("Beside the page")),
        _ => ("div", None),
    };
    Region {
        name: name.to_owned(),
        required,
        tag,
        label,
    }
}

/// The spec at `path` and the template of the recipe `id`, for `view`.
fn written(id: &str, path: &str, view: View) -> Result<Vec<Planned>, Error> {
    let recipe = catalog::recipe(id)?;
    let file = rules::snake(&view.name);
    let view = View {
        kebab: file.replace('_', "-"),
        file,
        spec: path.to_owned(),
        ..view
    };
    let spec = Planned {
        path: path.to_owned(),
        kind: recipe.output("spec")?.kind,
        recipe: recipe.id.clone(),
        text: format!(
            "name = {}\nabout = {}\n",
            entity::quote(&view.name),
            entity::quote(&view.about)
        ),
        region: None,
        anchor: None,
    };
    let names = [("kebab", view.kebab.as_str())];
    let made = outputs::rendered(&recipe, recipe.output(id)?, &names, &view)?;
    Ok(vec![spec, made])
}

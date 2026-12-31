//! The `guide` recipe: `ignibyte make:guide` writes a guide for the app's users or for
//! whoever runs it, `docs/guides/<name>.md`. Its spec, in `guides/`, names capabilities. A
//! region of the page tells each as the wiki's revision has it, and the rest is the
//! author's.

mod regions;
mod told;

use std::collections::BTreeSet;
use std::path::Path;

use serde::Deserialize;
use serde::Serialize;

use crate::catalog;
use crate::catalog::Recipe;
use crate::engine;
use crate::engine::Mode;
use crate::engine::Planned;
use crate::entity;
use crate::error::Error;
use crate::outputs;
use crate::product;
use crate::record;
use crate::record::Record;
use crate::render;
use crate::rules;
use crate::surface::Item;
use crate::wiki::Model;
use crate::wiki::Revision;
use crate::workflow::git;

/// The recipe's id.
pub(crate) const RECIPE: &str = "guide";

/// The folder of the specs.
const FOLDER: &str = "guides";

/// The folder of the pages.
const PAGES: &str = "docs";

/// What a spec's file name ends in.
const SUFFIX: &str = ".guide.toml";

/// Whom a guide is for.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Reader {
    /// Whoever uses the app.
    User,
    /// Whoever runs it.
    Operator,
}

impl Reader {
    /// The reader that `text` names.
    ///
    /// # Errors
    ///
    /// [`Error::Specs`] when it names none.
    pub(crate) fn parse(text: &str) -> Result<Self, Error> {
        match text {
            "user" => Ok(Self::User),
            "operator" => Ok(Self::Operator),
            _ => Err(Error::Specs(vec![format!(
                "`--for {text}` is no reader of a guide: `user` or `operator`"
            )])),
        }
    }

    /// Its name in a file.
    const fn name(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Operator => "operator",
        }
    }
}

/// A guide.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Guide {
    /// Its name, in Pascal case.
    name: String,
    /// One line saying what it is for.
    about: String,
    /// Whom it is for.
    #[serde(rename = "for")]
    reader: Reader,
    /// The capabilities it tells, in order.
    capabilities: Vec<String>,
}

impl Record for Guide {
    fn name(&self) -> &str {
        &self.name
    }

    fn problems(&self) -> Vec<String> {
        let mut out = record::named("guide", &self.name, &self.about);
        if self.capabilities.is_empty() {
            out.push("a guide tells at least one capability of the product".to_owned());
        }
        let numbered = self.capabilities.iter().enumerate();
        for (nth, name) in numbered {
            if self.capabilities.iter().take(nth).any(|one| one == name) {
                out.push(format!("the capability `{name}` is given twice"));
            }
        }
        out
    }
}

impl Guide {
    /// Each capability it tells, and to whom.
    fn memberships(&self) -> impl Iterator<Item = Membership> {
        let reader = self.reader.name();
        let names = self.capabilities.iter();
        names.map(move |name| (reader.to_owned(), name.clone()))
    }
}

/// What the page's template is given.
#[derive(Debug, Serialize)]
struct View<'spec> {
    /// The guide's name, in words.
    title: String,
    /// One line saying what it is for.
    about: &'spec str,
    /// The path of its spec.
    spec: &'spec str,
    /// Its regions, not told yet.
    regions: String,
}

/// What `make:guide` was given.
#[derive(Debug)]
pub(crate) struct Arguments<'given> {
    /// The guide.
    pub(crate) name: &'given str,
    /// `--about`.
    pub(crate) about: &'given str,
    /// `--for`.
    pub(crate) reader: Reader,
    /// Each `--capability`.
    pub(crate) capabilities: Vec<String>,
}

/// `ignibyte make:guide`.
///
/// # Errors
///
/// [`Error::Specs`] when it is refused, [`Error::Refused`] when a file of its name is
/// there, and what [`engine::apply`] returns.
pub(crate) fn make(root: &Path, given: Arguments<'_>, mode: Mode) -> Result<Vec<String>, Error> {
    let guide = Guide {
        name: given.name.to_owned(),
        about: given.about.to_owned(),
        reader: given.reader,
        capabilities: given.capabilities,
    };
    let mut problems = guide.problems();
    let known = product::capabilities(root)?;
    let missing = guide
        .capabilities
        .iter()
        .filter(|name| !known.iter().any(|(_, one)| one.name == **name));
    problems
        .extend(missing.map(|name| {
            format!("`{name}` is no capability; `ignibyte make:capability` tells one")
        }));
    if !problems.is_empty() {
        return Err(Error::Specs(problems));
    }
    let recipe = catalog::recipe(RECIPE)?;
    let plan = planned(&recipe, &guide)?;
    record::absent(root, &format!("make:guide {}", given.name), &plan)?;
    engine::apply(root, &plan, mode)
}

/// What `regenerate` keeps of the guides: their specs, and their pages.
///
/// # Errors
///
/// [`Error::Specs`] naming each spec that is refused.
pub(crate) fn current(root: &Path) -> Result<Vec<Planned>, Error> {
    let recipe = catalog::recipe(RECIPE)?;
    let mut out = Vec::new();
    for (_, guide) in all(root)? {
        out.extend(planned(&recipe, &guide)?);
    }
    Ok(out)
}

/// The guides as the surface names them.
///
/// # Errors
///
/// [`Error::Specs`] naming each spec that is refused.
pub(crate) fn items(root: &Path) -> Result<Vec<(&'static str, Item)>, Error> {
    let guides = all(root)?.into_iter();
    Ok(guides
        .map(|(path, guide)| {
            let item = Item {
                name: guide.name,
                about: Some(guide.about),
                path,
                uses: guide.capabilities,
                ..Item::default()
            };
            (RECIPE, item)
        })
        .collect())
}

/// Whether the app in `folder` has a guide, or a page that was one's.
///
/// # Errors
///
/// [`Error::Io`] when its folder cannot be read.
pub(crate) fn any(folder: &Path) -> Result<bool, Error> {
    Ok(!engine::stems(&folder.join(FOLDER), SUFFIX)?.is_empty() || !generated(folder)?.is_empty())
}

/// Each guide's page in `folder` with its regions as `revision` has them, and the author's
/// words as they are.
///
/// # Errors
///
/// [`Error::Refused`] naming each page that is gone, each region that was edited or is of
/// no capability, and each capability that is gone. [`Error::Specs`], and [`Error::Io`].
pub(crate) fn pages(folder: &Path, revision: &Revision) -> Result<Vec<(String, String)>, Error> {
    let recipe = catalog::recipe(RECIPE)?;
    let mut out = Vec::new();
    let mut faults = Vec::new();
    for (spec, guide) in all(folder)? {
        let path = path(&recipe, "page", &guide)?;
        let Some(text) = engine::read(&folder.join(&path))? else {
            faults.push(format!(
                "missing {path}; `ignibyte regenerate` writes it anew"
            ));
            continue;
        };
        let mut wanted = Vec::new();
        for name in &guide.capabilities {
            let mut known = revision.model.capabilities.iter();
            match known.find(|one| one.name == *name) {
                Some(one) => {
                    wanted.push((name.as_str(), told::region(guide.reader, one, revision)));
                }
                None => faults.push(format!(
                    "{spec}: it tells `{name}`, which is no capability any more"
                )),
            }
        }
        match regions::renewed(&path, &text, &revision.id, &wanted) {
            Ok(text) => out.push((path, text)),
            Err(found) => faults.extend(found),
        }
    }
    faults.extend(orphans(folder)?);
    if faults.is_empty() {
        Ok(out)
    } else {
        Err(Error::Refused(faults.join("\n  ")))
    }
}

/// A line for each page of `docs/` in `folder` that has a guide's regions and is no guide's.
///
/// # Errors
///
/// [`Error::Specs`] naming each spec that is refused, and [`Error::Io`].
pub(crate) fn orphans(folder: &Path) -> Result<Vec<String>, Error> {
    let recipe = catalog::recipe(RECIPE)?;
    let mut known = Vec::new();
    for (_, guide) in all(folder)? {
        known.push(path(&recipe, "page", &guide)?);
    }
    let pages = generated(folder)?.into_iter();
    Ok(pages
        .filter(|path| !known.contains(path))
        .map(|path| {
            format!("orphan {path}: it has a guide's regions, and no spec in `{FOLDER}/` is its")
        })
        .collect())
}

/// The pages of `docs/` in `folder` that have a guide's region.
fn generated(folder: &Path) -> Result<Vec<String>, Error> {
    let mut out = Vec::new();
    let paths = engine::within(&folder.join(PAGES))?;
    for path in paths {
        let path = format!("{PAGES}/{path}");
        let is_page = Path::new(&path).extension().is_some_and(|end| end == "md");
        if is_page && regions::any(&engine::read(&folder.join(&path))?.unwrap_or_default()) {
            out.push(path);
        }
    }
    Ok(out)
}

/// A capability that a guide tells, and to whom.
pub(crate) type Membership = (String, String);

/// What the guides of the commit `commit` of the app at `root` tell. A spec there that this
/// `ignibyte` does not read tells nothing.
///
/// # Errors
///
/// [`Error::Refused`] when git fails.
pub(crate) fn told_in(root: &Path, commit: &str) -> Result<BTreeSet<Membership>, Error> {
    let mut out = BTreeSet::new();
    let files = git::files(root, commit, &[FOLDER])?;
    let specs = files.iter().filter(|path| path.ends_with(SUFFIX));
    for path in specs {
        if let Ok(guide) = toml::from_str::<Guide>(&git::text(root, commit, path)?) {
            out.extend(guide.memberships());
        }
    }
    Ok(out)
}

/// What of `before` no guide in `folder` tells any more, though `model` still has it.
///
/// # Errors
///
/// [`Error::Specs`] naming each spec that is refused.
pub(crate) fn lost(
    folder: &Path,
    model: &Model,
    before: &BTreeSet<Membership>,
) -> Result<Vec<String>, Error> {
    let guides = all(folder)?;
    let now: BTreeSet<Membership> = guides
        .iter()
        .flat_map(|(_, one)| one.memberships())
        .collect();
    let mut out = Vec::new();
    let gone = before.difference(&now);
    for (reader, name) in gone {
        if model.capabilities.iter().any(|one| one.name == *name) {
            out.push(format!(
                "lost: a guide told `{name}` to its {reader}, and none does now; put it back, or \
                 name it in another guide for them"
            ));
        }
    }
    Ok(out)
}

/// An example in a guide's page of a scenario that the product has not.
#[derive(Debug)]
pub(crate) struct Stray {
    /// The page, and the line that opens the example.
    place: String,
    /// The scenario, as the page names it.
    name: String,
}

impl Stray {
    /// What a run's record may keep of it. The page may be a draft, so it is named only when
    /// it is one of `had`, the scenarios of the commit the app comes from.
    pub(crate) fn kept(&self, had: &BTreeSet<String>) -> String {
        if had.contains(&self.name) {
            format!(
                "{}: it shows `{}`, which the product has no more",
                self.place, self.name
            )
        } else {
            format!(
                "{}: it shows a scenario that neither the product nor the commit it comes from \
                 has; `ignibyte wiki revise --check` names it",
                self.place
            )
        }
    }

    /// What is said of it to who runs the command, and kept nowhere.
    pub(crate) fn said(&self) -> String {
        format!(
            "{}: it shows `{}`, and the product has no such scenario",
            self.place, self.name
        )
    }
}

/// Each example in the guides' pages in `folder` of a scenario that the product there has
/// not.
///
/// # Errors
///
/// [`Error::Specs`] naming each capability that is refused, and [`Error::Io`].
pub(crate) fn strays(folder: &Path) -> Result<Vec<Stray>, Error> {
    let pages = generated(folder)?;
    if pages.is_empty() {
        return Ok(Vec::new());
    }
    let known: BTreeSet<String> = product::capabilities(folder)?
        .iter()
        .flat_map(|(_, one)| one.addresses())
        .collect();
    let mut out = Vec::new();
    for path in pages {
        let text = engine::read(&folder.join(&path))?.unwrap_or_default();
        let shown = told::shown(&text).into_iter();
        out.extend(
            shown
                .filter(|(_, name)| !known.contains(*name))
                .map(|(line, name)| Stray {
                    place: format!("{path}:{line}"),
                    name: name.to_owned(),
                }),
        );
    }
    Ok(out)
}

/// Every guide in `root`, with its spec's path.
fn all(root: &Path) -> Result<Vec<(String, Guide)>, Error> {
    record::load(root, FOLDER, SUFFIX)
}

/// The path of the output `id` of `guide`.
fn path(recipe: &Recipe, id: &str, guide: &Guide) -> Result<String, Error> {
    let file = rules::snake(&guide.name);
    render::path(recipe, &recipe.output(id)?.path, &[("file", &file)])
}

/// What `make:guide` writes of `guide`.
fn planned(recipe: &Recipe, guide: &Guide) -> Result<Vec<Planned>, Error> {
    let spec = path(recipe, "spec", guide)?;
    let text = format!(
        "name = {}\nabout = {}\nfor = {}\n{}",
        entity::quote(&guide.name),
        entity::quote(&guide.about),
        entity::quote(guide.reader.name()),
        entity::array("capabilities", &guide.capabilities)
    );
    let file = rules::snake(&guide.name);
    let regions: Vec<String> = guide
        .capabilities
        .iter()
        .map(|name| regions::written(name, told::NONE, told::NOTHING))
        .collect();
    let view = View {
        title: file.replace('_', " "),
        about: &guide.about,
        spec: &spec,
        regions: regions.join("\n"),
    };
    let page = outputs::rendered(recipe, recipe.output("page")?, &[("file", &file)], &view)?;
    Ok(vec![
        Planned {
            path: spec.clone(),
            kind: recipe.output("spec")?.kind,
            recipe: recipe.id.clone(),
            text,
            region: None,
            anchor: None,
        },
        page,
    ])
}

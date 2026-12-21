//! The `export` recipe: a dashboard's panels as a CSV, asked for by a button
//! beside the dashboard's heading, made by a job and given to its owner alone.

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
use crate::error::Error;
use crate::outputs;
use crate::page;
use crate::page::Dashboard;
use crate::part;
use crate::record;
use crate::record::Record;
use crate::render;
use crate::rules;
use crate::surface::Item;
use crate::surface::Served;

/// The folder of the specs.
const FOLDER: &str = "exports";

/// The ending of a spec's file.
const SUFFIX: &str = ".export.toml";

/// The days a file is kept when the spec does not say.
const KEEP: u32 = 7;

/// The days a file may be kept.
const KEEPS: RangeInclusive<u32> = 1..=365;

/// What a button says when the spec does not say.
const LABEL: &str = "Export CSV";

/// The names that are files of the module, which no export may have.
const KEPT: [&str; 2] = ["Csv", "Mod"];

/// The output that is written once, with the first export.
const MIGRATION: &str = "migration";

/// The output whose file says the app has had an export.
const MARK: &str = "module";

/// The path a file is given back at.
const DOWNLOAD: &str = "/exports/{id}";

/// An export's spec, `exports/<file>.export.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Export {
    /// The export, in Pascal case.
    name: String,
    /// One line saying what it is for.
    about: String,
    /// The dashboard whose panels it holds, by its page's name in snake case.
    from: String,
    /// The panels it holds, in order; every panel when it names none.
    #[serde(default)]
    panels: Vec<String>,
    /// What its button says.
    label: Option<String>,
    /// The days its file is kept.
    keep: Option<u32>,
}

/// What `ignibyte make:export` is given.
#[derive(Debug)]
pub(crate) struct Arguments<'given> {
    /// The export, in Pascal case.
    pub(crate) name: &'given str,
    /// One line saying what it is for.
    pub(crate) about: &'given str,
    /// The dashboard, by its page's name.
    pub(crate) from: &'given str,
    /// The panels it holds.
    pub(crate) panels: Vec<String>,
    /// What its button says.
    pub(crate) label: Option<&'given str>,
    /// The days its file is kept, as typed.
    pub(crate) keep: Option<&'given str>,
    /// The version of the first export's migration.
    pub(crate) at: Option<&'given str>,
}

/// One export, as the templates are given it.
#[derive(Debug, Serialize)]
struct View {
    /// Its spec's path.
    spec: String,
    /// Its name.
    name: String,
    /// What it is for.
    about: String,
    /// Its name in snake case: its module and its job's.
    file: String,
    /// Its name in kebab case: its path and its files'.
    kebab: String,
    /// Where its button posts.
    path: String,
    /// The dashboard's module.
    page: String,
    /// The dashboard's path.
    page_path: String,
    /// Whether the dashboard counts the rows of who opens it alone.
    owned: bool,
    /// The panels it holds, as a Rust list's inside.
    panels: String,
    /// What its button says, as a Rust string.
    label: String,
    /// The days its file is kept.
    keep: u32,
    /// The roles its route is held to, as a Rust slice; none for any user.
    roles: Option<String>,
}

/// What the module's template is given.
#[derive(Debug, Serialize)]
struct Listing<'views> {
    /// Every export.
    exports: &'views [View],
    /// Whether one of them is held to roles.
    roled: bool,
}

/// What a dashboard's template is given of the exports that offer to it.
#[derive(Debug, Serialize)]
pub(crate) struct Offered {
    /// What its button says, as a Rust string.
    label: String,
    /// Where it posts.
    address: String,
}

impl Record for Export {
    fn name(&self) -> &str {
        &self.name
    }

    fn problems(&self) -> Vec<String> {
        let mut out = record::named("export", &self.name, &self.about);
        if KEPT.contains(&self.name.as_str()) || rules::is_keyword(&rules::snake(&self.name)) {
            out.push(format!(
                "`{}` names a file that is not the export's",
                self.name
            ));
        }
        if let Some(keep) = self.keep.filter(|keep| !KEEPS.contains(keep)) {
            out.push(format!(
                "`keep` is {keep}: a file is kept {} to {} days",
                KEEPS.start(),
                KEEPS.end()
            ));
        }
        if self
            .label
            .as_deref()
            .is_some_and(|label| label.trim().is_empty())
        {
            out.push("`label` is empty: a button says what it does".to_owned());
        }
        for (at, panel) in self.panels.iter().enumerate() {
            if self.panels.iter().take(at).any(|other| other == panel) {
                out.push(format!("`panels` names `{panel}` twice"));
            }
        }
        out
    }
}

impl Export {
    /// Its name in snake case.
    fn file(&self) -> String {
        rules::snake(&self.name)
    }

    /// Where its button posts.
    fn path(&self) -> String {
        format!("/{FOLDER}/{}", self.file().replace('_', "-"))
    }

    /// What its button says, as a Rust string.
    fn label(&self) -> String {
        format!("{:?}", self.label.as_deref().unwrap_or(LABEL))
    }

    /// Its spec, as the app keeps it.
    fn text(&self) -> String {
        let mut out = format!(
            "name = {}\nabout = {}\nfrom = {}\n",
            entity::quote(&self.name),
            entity::quote(&self.about),
            entity::quote(&self.from),
        );
        if !self.panels.is_empty() {
            out.push_str(&entity::array("panels", &self.panels));
        }
        if let Some(label) = &self.label {
            out.push_str(&format!("label = {}\n", entity::quote(label)));
        }
        if let Some(keep) = self.keep {
            out.push_str(&format!("keep = {keep}\n"));
        }
        out
    }

    /// Why it cannot be of `dashboards`, one line each; its dashboard when it can.
    fn fit<'all>(&self, dashboards: &'all [Dashboard]) -> Result<&'all Dashboard, Vec<String>> {
        let Some(dashboard) = dashboards.iter().find(|one| one.file == self.from) else {
            let names: Vec<&str> = dashboards.iter().map(|one| one.file.as_str()).collect();
            return Err(vec![format!(
                "`from` is `{}`, and the app has no such dashboard; it has {}",
                self.from,
                if names.is_empty() {
                    "none: `ignibyte make:dashboard` makes one".to_owned()
                } else {
                    names
                        .iter()
                        .map(|name| format!("`{name}`"))
                        .collect::<Vec<String>>()
                        .join(", ")
                }
            )]);
        };
        let unknown: Vec<String> = self
            .panels
            .iter()
            .filter(|panel| !dashboard.panels.contains(panel))
            .map(|panel| {
                format!(
                    "`panels` names `{panel}`, which `{}` has not; it has {}",
                    self.from,
                    dashboard.panels.join(", ")
                )
            })
            .collect();
        if unknown.is_empty() {
            Ok(dashboard)
        } else {
            Err(unknown)
        }
    }

    /// It as the templates are given it, of `dashboard`, from the spec at `spec`.
    fn view(&self, spec: &str, dashboard: &Dashboard) -> View {
        let file = self.file();
        let panels = if self.panels.is_empty() {
            &dashboard.panels
        } else {
            &self.panels
        };
        View {
            spec: spec.to_owned(),
            name: self.name.clone(),
            about: self.about.clone(),
            kebab: file.replace('_', "-"),
            file,
            path: self.path(),
            page: dashboard.file.clone(),
            page_path: dashboard.path.clone(),
            owned: dashboard.owned,
            panels: panels
                .iter()
                .map(|panel| format!("{panel:?}"))
                .collect::<Vec<String>>()
                .join(", "),
            label: self.label(),
            keep: self.keep.unwrap_or(KEEP),
            roles: dashboard.access.rust(),
        }
    }
}

/// Every export's spec, with its path, in path order.
///
/// # Errors
///
/// [`Error::Specs`] naming each spec that is refused.
pub(crate) fn all(root: &Path) -> Result<Vec<(String, Export)>, Error> {
    record::load(root, FOLDER, SUFFIX)
}

/// What the dashboard whose page is `file` offers of `exports`: a button each.
pub(crate) fn offered(root: &Path, file: &str) -> Result<Vec<Offered>, Error> {
    Ok(all(root)?
        .into_iter()
        .filter(|(_, export)| export.from == file)
        .map(|(_, export)| Offered {
            label: export.label(),
            address: export.path(),
        })
        .collect())
}

/// The paths of the dashboards an export is of.
///
/// # Errors
///
/// What [`all`] and [`page::dashboards`] return.
pub(crate) fn exported(root: &Path) -> Result<Vec<String>, Error> {
    let exports = all(root)?;
    if exports.is_empty() {
        return Ok(Vec::new());
    }
    let dashboards = page::dashboards(root)?;
    Ok(dashboards
        .into_iter()
        .filter(|one| exports.iter().any(|(_, export)| export.from == one.file))
        .map(|one| one.path)
        .collect())
}

/// `ignibyte make:export`: the export `given` describes.
///
/// # Errors
///
/// [`Error::Specs`] when it is refused; [`Error::Drift`] when the app is behind
/// its specs already; and what [`engine::apply`] returns.
pub(crate) fn make(root: &Path, given: Arguments<'_>, mode: Mode) -> Result<Vec<String>, Error> {
    let keep = given
        .keep
        .map(|text| {
            text.parse()
                .map_err(|_| Error::Specs(vec![format!("`--keep {text}` is no number of days")]))
        })
        .transpose()?;
    let export = Export {
        name: given.name.to_owned(),
        about: given.about.to_owned(),
        from: given.from.to_owned(),
        panels: given.panels,
        label: given.label.map(str::to_owned),
        keep,
    };
    let problems = export.problems();
    if !problems.is_empty() {
        return Err(Error::Specs(problems));
    }
    if !part::kept(root)? {
        return Err(Error::Specs(vec![
            "the app has no inbox, where an export says it is ready: `ignibyte \
             make:notification <Name> --about <text> --via app` makes it"
                .to_owned(),
        ]));
    }
    let recipe = catalog::recipe("export")?;
    let path = render::path(
        &recipe,
        &recipe.output("spec")?.path,
        &[("file", &export.file())],
    )?;
    entity::regenerate(root, Drops::Refused, None, Mode::Check)?;
    let mut exports = all(root)?;
    let new = [(path, export)];
    let seams: Vec<Planned> = plan(root, &new)?
        .into_iter()
        .filter(|one| one.kind == Kind::Seam)
        .collect();
    record::absent(root, &format!("make:export {}", given.name), &seams)?;
    exports.extend(new);
    exports.sort_by(|(left, _), (right, _)| left.cmp(right));
    let mut planned = plan(root, &exports)?;
    if engine::read(&root.join(&recipe.output(MARK)?.path))?.is_none() {
        let migration = recipe.output(MIGRATION)?;
        let version = entity::version(root, given.at)?;
        let mut first = outputs::planned(&recipe, migration)?;
        first.path = render::path(&recipe, &migration.path, &[("version", &version)])?;
        planned.push(first);
    }
    let mut out = engine::apply(root, &planned, mode)?;
    if mode == Mode::Write {
        out.extend(entity::regenerate(root, Drops::Refused, None, mode)?);
    }
    Ok(out)
}

/// What `regenerate` writes for the app's exports: nothing in an app that never
/// had one.
///
/// # Errors
///
/// [`Error::Specs`] naming each spec that is refused.
pub(crate) fn current(root: &Path) -> Result<Vec<Planned>, Error> {
    let exports = all(root)?;
    let planned = plan(root, &exports)?;
    let mut had = !exports.is_empty();
    for one in &planned {
        had = had || engine::holds(root, one)?;
    }
    if had { Ok(planned) } else { Ok(Vec::new()) }
}

/// The app's exports as the surface names them.
///
/// # Errors
///
/// What [`all`] returns.
pub(crate) fn items(root: &Path) -> Result<Vec<(&'static str, Item)>, Error> {
    Ok(all(root)?
        .into_iter()
        .map(|(path, export)| {
            let item = Item {
                name: export.name,
                about: Some(export.about),
                path,
                ..Item::default()
            };
            ("export", item)
        })
        .collect())
}

/// The routes of the app's exports: each button's, on its dashboard's page, and
/// the file's, which a capability tells by name.
///
/// # Errors
///
/// What [`all`] returns.
pub(crate) fn served(root: &Path) -> Result<Vec<Served>, Error> {
    let exports = all(root)?;
    let mut out: Vec<Served> = exports
        .iter()
        .map(|(_, export)| Served {
            method: "POST",
            uri: export.path(),
            handler: format!("{}::start", export.file()),
            page: Some(export.from.clone()),
            action: None,
            files: None,
            feed: None,
            choices: None,
            roles: Vec::new(),
        })
        .collect();
    if !exports.is_empty() {
        out.push(Served {
            method: "GET",
            uri: DOWNLOAD.to_owned(),
            handler: "exports::download".to_owned(),
            page: None,
            action: None,
            files: None,
            feed: None,
            choices: None,
            roles: Vec::new(),
        });
    }
    Ok(out)
}

/// Everything the recipe writes for `exports`, but the migration.
fn plan(root: &Path, exports: &[(String, Export)]) -> Result<Vec<Planned>, Error> {
    let recipe = catalog::recipe("export")?;
    let dashboards = page::dashboards(root)?;
    let mut views = Vec::new();
    let mut problems = Vec::new();
    for (path, export) in exports {
        match export.fit(&dashboards) {
            Ok(dashboard) => views.push(export.view(path, dashboard)),
            Err(found) => problems.extend(found.into_iter().map(|line| format!("{path}: {line}"))),
        }
        if exports
            .iter()
            .filter(|(_, other)| other.path() == export.path())
            .count()
            > 1
        {
            problems.push(format!(
                "{path}: `{}` is another export's path too",
                export.path()
            ));
        }
    }
    if !problems.is_empty() {
        problems.dedup();
        return Err(Error::Specs(problems));
    }
    let mut out = Vec::new();
    for output in recipe
        .outputs
        .iter()
        .filter(|output| output.id != MIGRATION)
    {
        match output.kind {
            Kind::Seam => out.extend(exports.iter().map(|(path, export)| Planned {
                path: path.clone(),
                kind: output.kind,
                recipe: recipe.id.clone(),
                text: export.text(),
                region: None,
                anchor: None,
            })),
            Kind::Wire => out.push(outputs::planned(&recipe, output)?),
            Kind::Generated | Kind::Region | Kind::Once => {
                if output.path.contains("{{") {
                    for view in &views {
                        let names = [("file", view.file.as_str())];
                        out.push(outputs::rendered(&recipe, output, &names, view)?);
                    }
                } else {
                    let listing = Listing {
                        exports: &views,
                        roled: views.iter().any(|view| view.roles.is_some()),
                    };
                    out.push(outputs::rendered(&recipe, output, &[], &listing)?);
                }
            }
        }
    }
    Ok(out)
}

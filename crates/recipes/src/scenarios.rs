//! The product's scenarios as browser specs. The `product` recipe writes
//! the runner, and the `capability` recipe one spec for each scenario, in
//! `tests/product/`: its steps by name, for the app to fill in. `ignibyte
//! scenarios` runs them on the built app and a database of their own.

use std::fs;
use std::io::ErrorKind;
use std::net::TcpListener;
use std::path::Path;

use serde::Serialize;

use crate::catalog;
use crate::engine;
use crate::engine::Planned;
use crate::error::Error;
use crate::outputs;
use crate::product;
use crate::product::Capability;
use crate::proof;
use crate::render;
use crate::rules;
use crate::surface;
use crate::tool;

/// The most characters a line of a scenario has: a spec then fits the width
/// the app's formatter keeps ([`rules::TS_WIDTH`]).
pub(crate) const LINE: usize = 90;

/// The folder of the specs and their runner.
const FOLDER: &str = "tests/product";

/// The file in it of what more than one of them does.
const SHARED: &str = "shared.ts";

/// The variable, or the line of `.env`, naming the scenarios' database.
const DATABASE: &str = "SCENARIO_DATABASE_URL";

/// The setting that names the disk the app stores files on.
const DISK: &str = "FILESYSTEM_DISK";

/// The scenarios' disk, which the shell's `src/config/filesystems.rs` gives
/// every app.
const DISK_NAME: &str = "scenarios";

/// Where that disk keeps its files, under the app's root.
const DISK_ROOT: &str = "storage/app/scenarios";

/// The one naming the app's own.
const OWN: &str = "DATABASE_URL";

/// What the list of every scenario is rendered with.
#[derive(Debug, Serialize)]
struct Listing {
    /// Every scenario, in the files' order.
    scenarios: Vec<View>,
}

/// One scenario as the templates write it: each text a TypeScript string.
#[derive(Debug, Serialize)]
struct View {
    /// Its capability's name.
    capability: String,
    /// Its id.
    scenario: String,
    /// Where it starts.
    starts: String,
    /// Its steps in the list, as the formatter lays them out.
    told: Vec<String>,
    /// Its steps in its spec, as the formatter lays them out.
    steps: Vec<String>,
    /// What is then true.
    outcome: String,
}

/// The runner, and a spec for each scenario of `capabilities`.
///
/// # Errors
///
/// What [`outputs::rendered`] returns.
pub(crate) fn planned(capabilities: &[(String, Capability)]) -> Result<Vec<Planned>, Error> {
    let listing = Listing {
        scenarios: capabilities
            .iter()
            .flat_map(|(_, one)| views(one))
            .collect(),
    };
    let mut out = Vec::new();
    let runner = catalog::recipe("product")?;
    // The helpers of the app's pages are written from the app, by `helpers`.
    let listed = runner
        .outputs
        .iter()
        .filter(|one| one.template.is_some() && one.id != "pages");
    for output in listed {
        out.push(outputs::rendered(&runner, output, &[], &listing)?);
    }
    let recipe = catalog::recipe("capability")?;
    let output = recipe.output("scenario")?;
    for view in &listing.scenarios {
        let names = [
            ("file", view.capability.as_str()),
            ("scenario", view.scenario.as_str()),
        ];
        out.push(outputs::rendered(&recipe, output, &names, view)?);
    }
    Ok(out)
}

/// Each scenario of `capability`, for the templates.
fn views(capability: &Capability) -> Vec<View> {
    capability
        .scenarios
        .iter()
        .map(|one| {
            let steps: Vec<String> = one.steps.iter().map(|step| rules::literal(step)).collect();
            View {
                capability: capability.name.clone(),
                scenario: one.id.clone(),
                starts: rules::literal(&one.starts),
                told: told(&steps),
                steps: match steps.as_slice() {
                    [step] => vec![format!("    steps: [[{step}, unwritten]],")],
                    _ => [
                        vec!["    steps: [".to_owned()],
                        steps
                            .iter()
                            .map(|step| format!("        [{step}, unwritten],"))
                            .collect(),
                        vec!["    ],".to_owned()],
                    ]
                    .concat(),
                },
                outcome: rules::literal(&one.outcome),
            }
        })
        .collect()
}

/// `steps` as the list of every scenario holds them: on one line where they
/// fit.
fn told(steps: &[String]) -> Vec<String> {
    let line = format!("        steps: [{}],", steps.join(", "));
    if line.chars().count() <= rules::TS_WIDTH {
        return vec![line];
    }
    let mut out = vec!["        steps: [".to_owned()];
    out.extend(steps.iter().map(|step| format!("            {step},")));
    out.push("        ],".to_owned());
    out
}

/// A line for each scenario of `capabilities` whose spec proves nothing:
/// it is not there, it is another's, a step is not written or is empty, or
/// its outcome expects nothing.
///
/// # Errors
///
/// [`Error::Io`] when a spec cannot be read.
pub(crate) fn unproved(
    root: &Path,
    capabilities: &[(String, Capability)],
) -> Result<Vec<String>, Error> {
    let recipe = catalog::recipe("capability")?;
    let output = recipe.output("scenario")?;
    let shared = engine::read(&root.join(FOLDER).join(SHARED))?.unwrap_or_default();
    let shared = proof::code(&shared);
    let mut out = Vec::new();
    for (_, capability) in capabilities {
        for one in &capability.scenarios {
            let names = [
                ("file", capability.name.as_str()),
                ("scenario", one.id.as_str()),
            ];
            let path = render::path(&recipe, &output.path, &names)?;
            let id = format!("{}/{}", capability.name, one.id);
            let reason = match engine::read(&root.join(&path))? {
                None => Some("it is missing; `ignibyte regenerate` writes it".to_owned()),
                Some(text) => proof::lacks(&proof::code(&text), &shared, &id),
            };
            out.extend(reason.map(|reason| format!("unproved {path}: {reason}")));
        }
    }
    Ok(out)
}

/// The program that serves such an app to a browser, which the audit and the
/// likeness each write beside their own.
pub(crate) const APP: &str = include_str!("scenarios/app.ts");

/// A built app with an empty, migrated database of its own, and an address to
/// serve it at.
#[derive(Debug)]
pub(crate) struct Ready {
    /// The database's URL.
    database: String,
    /// The app's binary.
    binary: String,
    /// The address, with its port.
    address: String,
}

impl Ready {
    /// What its runner finds in the environment: the scenarios' database, and
    /// their disk.
    pub(crate) fn environment(&self) -> [(&str, &str); 4] {
        [
            (OWN, &self.database),
            (DISK, DISK_NAME),
            ("SCENARIO_BINARY", &self.binary),
            ("SCENARIO_ADDRESS", &self.address),
        ]
    }

    /// The same app at `root`, with its database emptied and migrated again and another
    /// address, for a run that begins anew.
    ///
    /// # Errors
    ///
    /// What [`ready`] returns, but for a build's.
    pub(crate) fn renewed(self, root: &Path) -> Result<Self, Error> {
        Self::emptied(root, self.binary)
    }

    /// The app at `root`, built as `binary`, on the scenarios' database, which is read and
    /// refused here each time, and only then emptied and migrated.
    fn emptied(root: &Path, binary: String) -> Result<Self, Error> {
        let database = database(root)?;
        let of = [(OWN, database.as_str())];
        tool::run(root, &binary, &["migrate:fresh", "--force"], &of)?;
        // The files of the rows just emptied go with them.
        let disk = root.join(DISK_ROOT);
        match fs::remove_dir_all(&disk) {
            Err(error) if error.kind() != ErrorKind::NotFound => {
                return Err(Error::io(format!("empty {}", disk.display()))(error));
            }
            _ => {}
        }
        Ok(Self {
            database,
            binary,
            address: free()?,
        })
    }
}

/// Builds the app at `root`, and empties and migrates the scenarios'
/// database.
///
/// # Errors
///
/// [`Error::Refused`] when the app names no database for the scenarios or
/// names its own, and when a build or the migrations fail.
pub(crate) fn ready(root: &Path) -> Result<Ready, Error> {
    // An app with no database for them is not built.
    database(root)?;
    tool::run(root, "cargo", &["build", "--quiet", "--locked"], &[])?;
    // An app with nothing to build has no such script.
    tool::run(
        root,
        "npm",
        &["run", "--silent", "--if-present", "build"],
        &[],
    )?;
    let binary = std::path::absolute(root.join(surface::built(root)?))
        .map_err(Error::io("find the app's binary"))?;
    Ready::emptied(root, binary.to_string_lossy().into_owned())
}

/// The most times `--repeat` runs each scenario.
const MOST_REPEATS: usize = 100;

/// `ignibyte scenarios`: builds the app at `root`, empties and migrates the
/// scenarios' database, and runs the specs of `names` on it, each `repeat`
/// times. A name is a capability, every scenario of it, or
/// `<capability>/<scenario>`; with none, every scenario runs, once unless said.
///
/// # Errors
///
/// [`Error::Refused`] before anything is built when the app has no product
/// model, a name is no capability or scenario of it, or `repeat` is not 1 to
/// [`MOST_REPEATS`]; when a scenario fails; and what [`ready`] returns.
pub(crate) fn run(
    root: &Path,
    names: &[String],
    repeat: Option<&str>,
) -> Result<Vec<String>, Error> {
    let model = product::model(root)?;
    let (filters, count) = chosen(&model, names)?;
    let times = repeats(repeat)?;
    let ready = ready(root)?;
    let times_text = times.to_string();
    let mut arguments = vec!["--no-install", "playwright", "test", "--config", FOLDER];
    if times > 1 {
        arguments.extend(["--repeat-each", times_text.as_str()]);
    }
    arguments.extend(filters.iter().map(String::as_str));
    tool::run(root, "npx", &arguments, &ready.environment())?;
    let ran = count.saturating_mul(times);
    Ok(vec![format!("ignibyte scenarios: {ran} passed")])
}

/// What Playwright is given to run `names` of `model`, a folder or a spec each,
/// and how many scenarios that is. No name is every scenario.
fn chosen(model: &product::Model, names: &[String]) -> Result<(Vec<String>, usize), Error> {
    let every: usize = model
        .capabilities
        .iter()
        .map(|(_, one)| one.scenarios.len())
        .sum();
    if names.is_empty() {
        return Ok((Vec::new(), every));
    }
    let mut filters = Vec::new();
    let mut count = 0;
    for name in names {
        let (wanted, scenario) = name
            .split_once('/')
            .map_or((name.as_str(), None), |(one, id)| (one, Some(id)));
        let Some(capability) = model
            .capabilities
            .iter()
            .map(|(_, one)| one)
            .find(|one| one.name == wanted)
        else {
            let known: Vec<&str> = model
                .capabilities
                .iter()
                .map(|(_, one)| one.name.as_str())
                .collect();
            return Err(Error::Refused(format!(
                "`{name}`: the product model has no capability `{wanted}`; it has {}",
                known.join(", ")
            )));
        };
        match scenario {
            None => {
                filters.push(format!("{FOLDER}/{wanted}/"));
                count += capability.scenarios.len();
            }
            Some(id) if capability.scenarios.iter().any(|one| one.id == id) => {
                filters.push(format!("{FOLDER}/{wanted}/{id}.spec.ts"));
                count += 1;
            }
            Some(id) => {
                let known: Vec<&str> = capability
                    .scenarios
                    .iter()
                    .map(|one| one.id.as_str())
                    .collect();
                return Err(Error::Refused(format!(
                    "`{name}`: the capability `{wanted}` has no scenario `{id}`; it has {}",
                    known.join(", ")
                )));
            }
        }
    }
    Ok((filters, count))
}

/// How many times each scenario runs: `repeat`, 1 to [`MOST_REPEATS`], or once.
fn repeats(repeat: Option<&str>) -> Result<usize, Error> {
    let Some(given) = repeat else {
        return Ok(1);
    };
    match given.parse::<usize>() {
        Ok(times) if (1..=MOST_REPEATS).contains(&times) => Ok(times),
        _ => Err(Error::Refused(format!(
            "`--repeat {given}`: a scenario runs 1 to {MOST_REPEATS} times"
        ))),
    }
}

/// The address of a port nothing listens on.
fn free() -> Result<String, Error> {
    TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .map(|address| address.to_string())
        .map_err(Error::io("find a free port"))
}

/// The scenarios' database, which each run empties.
///
/// # Errors
///
/// [`Error::Refused`], and no URL in the reason, when the app names none or
/// it has the name of the app's own.
fn database(root: &Path) -> Result<String, Error> {
    let Some(url) = setting(root, DATABASE)? else {
        return Err(Error::Refused(format!(
            "`{DATABASE}` is not set, in the environment or in `.env`: the scenarios run on a \
             database of their own, which each run empties"
        )));
    };
    if setting(root, OWN)?.is_some_and(|own| named(&own) == named(&url)) {
        return Err(Error::Refused(format!(
            "`{DATABASE}` names the database `{}`, which is the app's own (`{OWN}`): each run \
             empties it; make another",
            named(&url)
        )));
    }
    Ok(url)
}

/// The name of the database at `url`.
fn named(url: &str) -> &str {
    let path = url.split('?').next().unwrap_or_default();
    path.rsplit('/').next().unwrap_or_default()
}

/// The setting `name`: the environment's, or the app's `.env`'s; none when
/// it is empty.
fn setting(root: &Path, name: &str) -> Result<Option<String>, Error> {
    if let Ok(value) = std::env::var(name) {
        return Ok(Some(value).filter(|value| !value.is_empty()));
    }
    let text = engine::read(&root.join(".env"))?.unwrap_or_default();
    Ok(text
        .lines()
        .filter_map(|line| line.trim().strip_prefix(name)?.strip_prefix('='))
        .map(|value| value.trim().trim_matches(['"', '\'']).to_owned())
        .next_back()
        .filter(|value| !value.is_empty()))
}

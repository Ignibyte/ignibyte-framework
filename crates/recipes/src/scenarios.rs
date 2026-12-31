//! The product's scenarios as browser specs. The `product` recipe writes
//! the runner, and the `capability` recipe one spec for each scenario, in
//! `tests/product/`: its steps by name, for the app to fill in. `ignibyte
//! scenarios` runs them on the built app and a database of their own.

pub(crate) mod clock;
mod seen;

use std::fs;
use std::io::ErrorKind;
use std::net::TcpListener;
use std::path::Path;

use rustal_wf::Tried;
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
    let has_clock = capabilities
        .iter()
        .any(|(_, capability)| capability.scenarios.iter().any(|one| one.clock));
    // The helpers of the app's pages are written from the app, by `helpers`, and the
    // clock's only where a scenario moves it.
    let listed = runner.outputs.iter().filter(|one| {
        one.template.is_some() && one.id != "pages" && (one.id != "clock" || has_clock)
    });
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

/// A scenario a run was asked for.
#[derive(Debug)]
struct Chosen<'model> {
    /// Its capability's name.
    capability: &'model str,
    /// Its id.
    id: &'model str,
    /// Whether its steps move the app's clock.
    has_clock: bool,
}

impl Chosen<'_> {
    /// Its name, as a requirement and a pass have it.
    fn name(&self) -> String {
        format!("{}{}/{}", product::SCENARIO, self.capability, self.id)
    }

    /// Its spec, which is what Playwright is given to run it alone.
    fn file(&self) -> String {
        path(self.capability, self.id)
    }
}

/// `ignibyte scenarios`: builds the app at `root`, empties and migrates the
/// scenarios' database, and runs the specs of `names` on it, each `repeat`
/// times. A name is a capability, every scenario of it, or
/// `<capability>/<scenario>`; with none, every scenario runs, once unless said.
///
/// One whose steps move the clock runs after the others, each time in a round of its own
/// ([`clock`]). A run that fails stops none after it.
///
/// # Errors
///
/// [`Error::Refused`] before anything is built when the app has no product
/// model, a name is no capability or scenario of it, or `repeat` is not 1 to
/// [`MOST_REPEATS`]; when a scenario fails; and what [`ready`] and [`clock::built`] return.
pub(crate) fn run(
    root: &Path,
    names: &[String],
    repeat: Option<&str>,
) -> Result<Vec<String>, Error> {
    observed(root, names, repeat)?.told()
}

/// What a run of an app's tests came to: each thing it tried, held or not.
#[derive(Debug)]
pub(crate) struct Ran {
    /// What it says when it is green.
    pub(crate) lines: Vec<String>,
    /// Each thing that was tried.
    pub(crate) tried: Vec<Tried>,
    /// Why it is red; none when it is green.
    pub(crate) failure: Option<Error>,
}

impl Ran {
    /// Its lines.
    ///
    /// # Errors
    ///
    /// Its failure.
    pub(crate) fn told(self) -> Result<Vec<String>, Error> {
        self.failure.map_or(Ok(self.lines), Err)
    }
}

/// [`run`], with what each scenario showed. One that fails is no error here: it is told.
///
/// # Errors
///
/// What [`run`] returns before a scenario is run.
pub(crate) fn observed(root: &Path, names: &[String], repeat: Option<&str>) -> Result<Ran, Error> {
    let model = product::model(root)?;
    let chosen = chosen(&model, names)?;
    let times = repeats(repeat)?;
    let count = chosen.len().saturating_mul(times);
    let (clocked, others): (Vec<Chosen<'_>>, Vec<Chosen<'_>>) =
        chosen.into_iter().partition(|one| one.has_clock);
    let mut shown = seen::Shown::default();
    let ready = ready(root)?;
    // Built before anything runs, so that one that does not build is told at once.
    let program = if clocked.is_empty() {
        None
    } else {
        Some(clock::built(root)?)
    };
    let mut failed: Vec<(String, Error)> = Vec::new();
    // Playwright given no file runs every one, so a part with none in it is not run.
    if !others.is_empty() || clocked.is_empty() {
        let files: Vec<String> = if clocked.is_empty() {
            names.iter().map(|name| filter(name)).collect()
        } else {
            others.iter().map(Chosen::file).collect()
        };
        let times_text = times.to_string();
        let mut arguments: Vec<&str> = Vec::new();
        if times > 1 {
            arguments.extend(["--repeat-each", times_text.as_str()]);
        }
        arguments.extend(files.iter().map(String::as_str));
        if let Err(error) = play(root, &arguments, &ready.environment(), &mut shown) {
            failed.push(("the scenarios with no clock".to_owned(), error));
        }
    }
    if let Some(program) = program {
        for one in &clocked {
            for nth in 1..=times {
                if let Err(error) = clock::round(root, &program, one, nth, &mut shown) {
                    let name = format!("{}/{}, time {nth} of {times}", one.capability, one.id);
                    failed.push((name, error));
                }
            }
        }
    }
    let mut tried = Vec::new();
    let every = others.iter().chain(&clocked);
    for one in every {
        tried.push(shown.of(root, one, times)?);
    }
    // What ran is counted by its report, and not by the runner's word alone.
    if let Some(one) = tried.iter().find(|one| !one.held)
        && failed.is_empty()
    {
        let why = Error::Refused(
            "it is not reported to have run each time it was asked for, and passed".to_owned(),
        );
        failed.push((one.name.clone(), why));
    }
    if failed.is_empty() {
        return Ok(Ran {
            lines: vec![format!("ignibyte scenarios: {count} passed")],
            tried,
            failure: None,
        });
    }
    if clocked.is_empty()
        && let Some((_, error)) = failed.pop()
    {
        return Ok(Ran {
            lines: Vec::new(),
            tried,
            failure: Some(error),
        });
    }
    let lines: Vec<String> = failed
        .iter()
        .map(|(name, error)| format!("{name}: {error}"))
        .collect();
    Ok(Ran {
        lines: Vec::new(),
        tried,
        failure: Some(Error::Refused(format!(
            "the scenarios failed, each as its run says above:\n  {}",
            lines.join("\n  ")
        ))),
    })
}

/// The spec of the scenario `id` of `capability`.
pub(crate) fn path(capability: &str, id: &str) -> String {
    format!("{FOLDER}/{capability}/{id}.spec.ts")
}

/// What Playwright is given for `name`, as it was asked for: a capability's folder, or a
/// scenario's spec.
fn filter(name: &str) -> String {
    if name.contains('/') {
        format!("{FOLDER}/{name}.spec.ts")
    } else {
        format!("{FOLDER}/{name}/")
    }
}

/// Runs Playwright on the specs in the app at `root`, with `arguments` after its own, and
/// adds what its report says to `shown`.
fn play(
    root: &Path,
    arguments: &[&str],
    environment: &[(&str, &str)],
    shown: &mut seen::Shown,
) -> Result<(), Error> {
    let own = ["--no-install", "playwright", "test", "--config", FOLDER];
    let report = seen::Report::new(root)?;
    let mut environment = environment.to_vec();
    environment.push((seen::FILE, report.path()));
    let ran = tool::run(
        root,
        "npx",
        &[&own, seen::REPORTERS.as_slice(), arguments].concat(),
        &environment,
    );
    // The runner's own failure is the one to tell.
    let told = report.told(shown);
    ran.and(told)
}

/// The scenarios `names` ask for of `model`, each once, in the model's order. No name is
/// every scenario.
fn chosen<'model>(
    model: &'model product::Model,
    names: &[String],
) -> Result<Vec<Chosen<'model>>, Error> {
    let capabilities: Vec<&Capability> = model.capabilities.iter().map(|(_, one)| one).collect();
    let mut wanted: Vec<(&str, Option<&str>)> = Vec::new();
    for name in names {
        let (capability, scenario) = name
            .split_once('/')
            .map_or((name.as_str(), None), |(one, id)| (one, Some(id)));
        let Some(found) = capabilities.iter().find(|one| one.name == capability) else {
            let known: Vec<&str> = capabilities.iter().map(|one| one.name.as_str()).collect();
            return Err(Error::Refused(format!(
                "`{name}`: the product model has no capability `{capability}`; it has {}",
                known.join(", ")
            )));
        };
        if let Some(id) = scenario
            && !found.scenarios.iter().any(|one| one.id == id)
        {
            let known: Vec<&str> = found.scenarios.iter().map(|one| one.id.as_str()).collect();
            return Err(Error::Refused(format!(
                "`{name}`: the capability `{capability}` has no scenario `{id}`; it has {}",
                known.join(", ")
            )));
        }
        wanted.push((capability, scenario));
    }
    let is_wanted = |capability: &str, id: &str| {
        wanted.is_empty()
            || wanted
                .iter()
                .any(|(of, one)| *of == capability && one.is_none_or(|one| one == id))
    };
    Ok(capabilities
        .iter()
        .flat_map(|capability| capability.scenarios.iter().map(|one| (*capability, one)))
        .filter(|(capability, one)| is_wanted(&capability.name, &one.id))
        .map(|(capability, one)| Chosen {
            capability: &capability.name,
            id: &one.id,
            has_clock: one.clock,
        })
        .collect())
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

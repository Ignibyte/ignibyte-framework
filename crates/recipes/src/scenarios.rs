//! The product's scenarios as browser specs. The `product` recipe writes
//! the runner, and the `capability` recipe one spec for each scenario, in
//! `tests/product/`: its steps by name, for the app to fill in. `ignibyte
//! scenarios` runs them on the built app and a database of their own.

use std::net::TcpListener;
use std::path::Path;

use serde::Serialize;

use crate::catalog;
use crate::catalog::Kind;
use crate::engine;
use crate::engine::Planned;
use crate::error::Error;
use crate::outputs;
use crate::product;
use crate::product::Capability;
use crate::render;
use crate::rules;
use crate::surface;
use crate::tool;

/// The most characters a line of a scenario has: a spec then fits the width
/// the app's formatter keeps ([`rules::TS_WIDTH`]).
pub(crate) const LINE: usize = 90;

/// The folder of the specs and their runner.
const FOLDER: &str = "tests/product";

/// The variable, or the line of `.env`, naming the scenarios' database.
const DATABASE: &str = "SCENARIO_DATABASE_URL";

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
    for output in runner
        .outputs
        .iter()
        .filter(|one| one.kind == Kind::Generated)
    {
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
                Some(text) => lacks(&code(&text), &id),
            };
            out.extend(reason.map(|reason| format!("unproved {path}: {reason}")));
        }
    }
    Ok(out)
}

/// What a spec whose code is `code` lacks as the proof of the scenario `id`;
/// none when it lacks nothing that can be read.
fn lacks(code: &str, id: &str) -> Option<String> {
    let outcome = code.rsplit_once("outcome:[").map(|(_, after)| after);
    if !code.contains(&format!("scenario('{id}',")) {
        Some(format!("it does not call `scenario('{id}', …)`"))
    } else if code.contains(",unwritten") {
        Some("a step is not written; say what it does in place of `unwritten`".to_owned())
    } else if code.contains("=>{}") {
        Some("a step does nothing".to_owned())
    } else if !outcome.is_some_and(|after| after.contains("expect(")) {
        Some("its outcome expects nothing; check it with `expect`".to_owned())
    } else {
        None
    }
}

/// `text`, TypeScript, without its comments and the white space outside its
/// strings.
fn code(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text.chars().peekable();
    // The mark that closes the string being read.
    let mut within: Option<char> = None;
    while let Some(c) = rest.next() {
        match within {
            Some(mark) => {
                out.push(c);
                if c == '\\' {
                    out.extend(rest.next());
                } else if c == mark {
                    within = None;
                }
            }
            None if c == '/' && rest.peek() == Some(&'/') => {
                while rest.next_if(|c| *c != '\n').is_some() {}
            }
            None if c == '/' && rest.peek() == Some(&'*') => {
                let mut last = ' ';
                for c in rest.by_ref().skip(1) {
                    if last == '*' && c == '/' {
                        break;
                    }
                    last = c;
                }
            }
            None => {
                if matches!(c, '\'' | '"' | '`') {
                    within = Some(c);
                }
                if !c.is_whitespace() {
                    out.push(c);
                }
            }
        }
    }
    out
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
    /// What its runner finds in the environment.
    pub(crate) fn environment(&self) -> [(&str, &str); 3] {
        [
            (OWN, &self.database),
            ("SCENARIO_BINARY", &self.binary),
            ("SCENARIO_ADDRESS", &self.address),
        ]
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
    let database = database(root)?;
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
    let binary = binary.to_string_lossy().into_owned();
    let of = [(OWN, database.as_str())];
    tool::run(root, &binary, &["migrate:fresh", "--force"], &of)?;
    Ok(Ready {
        database,
        binary,
        address: free()?,
    })
}

/// `ignibyte scenarios`: builds the app at `root`, empties and migrates the
/// scenarios' database, and runs every spec on it.
///
/// # Errors
///
/// [`Error::Refused`] when the app has no product model and when a scenario
/// fails, and what [`ready`] returns.
pub(crate) fn run(root: &Path) -> Result<Vec<String>, Error> {
    let model = product::model(root)?;
    let ready = ready(root)?;
    tool::run(
        root,
        "npx",
        &["--no-install", "playwright", "test", "--config", FOLDER],
        &ready.environment(),
    )?;
    let count: usize = model
        .capabilities
        .iter()
        .map(|(_, one)| one.scenarios.len())
        .sum();
    Ok(vec![format!("ignibyte scenarios: {count} passed")])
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

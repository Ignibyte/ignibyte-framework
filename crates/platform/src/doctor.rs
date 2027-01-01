//! Whether each thing the command stands on is sound, and what to do when one is not.

use std::fs;
use std::path::Path;

use ignibyte_pair::here;
use ignibyte_project::Reading;
use ignibyte_project::Refusal;
use ignibyte_project::Word as Its;
use serde::Serialize;
use serde_json::Map;
use serde_json::Value;

use crate::ask;
use crate::ask::Answer;
use crate::choices::Browser;
use crate::engines::Engines;
use crate::fault::Fault;
use crate::home::Home;
use crate::ledger;
use crate::ledger::Ledger;
use crate::said::field;
use crate::said::list;
use crate::setup;
use crate::work;

/// One thing, and whether it is sound.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    /// What was looked at.
    pub what: String,
    /// Whether it is sound.
    pub ok: bool,
    /// What is so, and what to do when it is not sound.
    pub says: String,
}

impl Finding {
    /// `what` is sound.
    fn sound(what: impl Into<String>, says: impl Into<String>) -> Self {
        Self {
            what: what.into(),
            ok: true,
            says: says.into(),
        }
    }

    /// `what` is not.
    fn fault(what: impl Into<String>, why: &impl ToString) -> Self {
        Self {
            what: what.into(),
            ok: false,
            says: why.to_string(),
        }
    }

    /// `what`, sound or not as `done` is.
    fn of(what: impl Into<String>, says: impl Into<String>, done: Result<(), Fault>) -> Self {
        match done {
            Ok(()) => Self::sound(what, says),
            Err(fault) => Self::fault(what, &fault),
        }
    }
}

/// The command itself, and which one `PATH` has.
fn installation(engines: &Engines, all: &mut Vec<Finding>) {
    let command = engines.home.command();
    let says = command.display().to_string();
    all.push(Finding::of("command", says, engines.program()));
    let first = setup::first();
    let is_ours = first
        .as_ref()
        .and_then(|path| fs::canonicalize(path).ok())
        .is_some_and(|path| path == command);
    let says = match first {
        Some(path) if is_ours => format!("{} is this one", path.display()),
        Some(path) => format!(
            "{} is another, and is left as it is; `env` puts this one first in a shell",
            path.display()
        ),
        None => "there is no `ignibyte`; `env` puts this one first in a shell".to_owned(),
    };
    // Another one there is how a machine may be, and no fault of this installation.
    all.push(Finding::sound("PATH", says));
    let browser = engines.choices.browser;
    let says = match browser {
        Some(browser) => browser.as_str().to_owned(),
        None => format!("{}, until one is chosen", Browser::Agent.as_str()),
    };
    all.push(Finding::sound("browser", says));
}

/// Every release, and what is in the place of one.
fn releases(engines: &Engines, at: &Path, all: &mut Vec<Finding>) {
    let known = engines.known();
    for its in known.iter().map(|one| &one.provider) {
        let is_chosen = engines.choices.release_of(&its.engine) == Some(&its.revision);
        let says = if !engines.choices.may_make(&its.engine, &its.revision) {
            "its document alone: its projects are known, and with no adapter it cannot make or \
             work on one; its owner has to give it"
        } else if is_chosen {
            "whole; chosen for new projects"
        } else {
            "whole"
        };
        let sound = engines.sound(&its.engine, &its.revision);
        // Why it makes no new project. Those that are there are worked on all the same.
        let says = if sound.is_ok() && engines.choices.may_make(&its.engine, &its.revision) {
            match engines.seen(&its.engine, &its.revision, at, None) {
                Ok(_) => format!("{says}; qualified for local development on this machine"),
                Err(why) => format!("{says}; not qualified, so it makes none: {why}"),
            }
        } else {
            says.to_owned()
        };
        all.push(Finding::of(
            format!("release {} {}", its.engine, its.revision),
            says,
            sound,
        ));
    }
    for (path, why) in &engines.unsound {
        all.push(Finding::fault(path.display().to_string(), why));
    }
    for one in &engines.choices.chosen {
        let is_there = known.iter().any(|known| {
            known.provider.engine == one.engine && known.provider.revision == one.release
        });
        if !is_there {
            all.push(Finding::fault(
                format!("choice {}", one.engine),
                &format!(
                    "new projects are to be made by {}, which is not there or not sound; restore \
                     it, or choose another with `configure`",
                    one.release
                ),
            ));
        }
    }
}

/// What began here and nobody knows the outcome of.
fn operations(home: &Home, all: &mut Vec<Finding>) {
    match Ledger::of(home).view().and_then(|view| view.open()) {
        Ok(open) if open.is_empty() => {}
        Ok(open) => all.push(Finding::fault(
            "operations",
            &format!(
                "{} of which nobody knows what came; `reconcile` tells them",
                open.len()
            ),
        )),
        Err(refusal) => all.push(Finding::fault("operations", &refusal)),
    }
}

/// The tools of an engine, as its adapter answered of them.
fn tools(engine: &str, answer: &Answer, all: &mut Vec<Finding>) {
    if let Some(fault) = answer.fault() {
        all.push(Finding::fault(format!("adapter of {engine}"), &fault));
        return;
    }
    let named = list(&answer.result, "prerequisites");
    if named.is_empty() {
        all.push(Finding::sound(
            format!("tools of {engine}"),
            "its adapter names none",
        ));
    }
    for one in named {
        let what = format!("tool {}", field(one, "name"));
        let fault = field(one, "fault");
        all.push(if fault.is_empty() {
            let (version, path) = (field(one, "version"), field(one, "path"));
            Finding::sound(what, format!("{version}, {path}"))
        } else {
            Finding::fault(what, &format!("{fault}; install it"))
        });
    }
}

/// What an adapter is asked for its tools.
fn wanted() -> Map<String, Value> {
    Map::from_iter([("prerequisites".to_owned(), true.into())])
}

/// The project `reading`: its lock, its hooks and its engine's tools.
fn project(engines: &Engines, reading: &Reading, all: &mut Vec<Finding>) {
    let its = format!("{} of `{}`", reading.root.display(), reading.engine);
    all.push(Finding::sound(
        "project",
        format!("{its}, recorded with {}", reading.revision),
    ));
    let lock = engines.project(&reading.root, None, /* is_locked */ true);
    all.push(match lock {
        Ok(_) => Finding::sound("lock", "the recorded one"),
        Err(refusal) if refusal.word() == Its::LockDiffers => Finding::fault(
            "lock",
            // The last words are a line to type as it is.
            &format!(
                "`{}` is not as it is recorded, with the same packages of the engine's; look at \
                 what changed, then: ignibyte relock --was {}",
                reading.lock.path, reading.file
            ),
        ),
        Err(refusal) => Finding::fault("lock", &refusal),
    });
    let answer = match work::discovered(engines, reading, wanted()) {
        Ok(answer) => answer,
        Err(fault) => {
            all.push(Finding::fault(
                format!("adapter of {}", reading.engine),
                &fault,
            ));
            return;
        }
    };
    for hooks in list(&answer.result, "hooks") {
        let by = field(hooks, "by");
        let says = match by {
            "record" => "ask by the record",
            "path" | "mixed" => {
                "ask the `ignibyte` in PATH: start the client in a shell with the lines of `env`"
            }
            "none" => "there are none",
            _ => "cannot be read",
        };
        let what = format!("hooks {}", field(hooks, "client"));
        all.push(if by == "unreadable" {
            Finding::fault(what, &says)
        } else {
            Finding::sound(what, says)
        });
    }
    tools(&reading.engine, &answer, all);
}

/// Looks at the installation, at each release and, in a project, at that and the tools its engine
/// needs. Elsewhere the tools of `engine` are asked, when one is meant, and else none.
///
/// # Errors
///
/// What reading the installation's file refuses, for then nothing can be said of the rest.
pub fn doctor(home: &Home, engine: Option<&str>) -> Result<Vec<Finding>, Fault> {
    let engines = Engines::of(home)?;
    let at = here()?;
    let mut all = Vec::new();
    installation(&engines, &mut all);
    releases(&engines, &at, &mut all);
    operations(home, &mut all);
    match engines.project(&at, engine, /* is_locked */ false) {
        Ok(reading) => project(&engines, &reading, &mut all),
        Err(refusal) if refusal.word() == Its::NoProject => {
            all.push(Finding::sound("project", "this folder is in none"));
            match engine {
                Some(engine) => match alone(&engines, engine) {
                    Ok(answer) => tools(engine, &answer, &mut all),
                    Err(fault) => all.push(Finding::fault(format!("engine {engine}"), &fault)),
                },
                None => all.push(Finding::sound(
                    "tools",
                    "not looked at: say whose, with `--flavor`",
                )),
            }
        }
        Err(refusal) => all.push(Finding::fault("project", &refusal)),
    }
    Ok(all)
}

/// Asks the adapter of `engine` for its tools, with no project.
fn alone(engines: &Engines, engine: &str) -> Result<Answer, Fault> {
    let release = engines.choices.release_of(engine).ok_or_else(|| {
        Refusal::new(
            Its::ProviderMissing,
            format!("no release of `{}` is installed", engine.escape_debug()),
        )
    })?;
    let adapter = engines.adapter(engine, release)?;
    let mut fields = wanted();
    fields.insert("engine".to_owned(), engine.into());
    let request = ask::request(&ledger::id(None)?, "discover", fields);
    ask::ask(&adapter, &request, None).map_err(|silent| *silent.fault)
}

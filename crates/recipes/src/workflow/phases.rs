//! What each phase passes on. The engine runs every check here itself: no
//! command takes a result from its caller.

use std::path::Path;

use rustal_wf::Phase;
use rustal_wf::Run;

use crate::check;
use crate::check::Scope;
use crate::engine::Mode;
use crate::entity;
use crate::entity::Drops;
use crate::error::Error;
use crate::scenarios;
use crate::specs;
use crate::specs::State;
use crate::workflow::git;

/// The folders a plan is written in; `docs/` beside them. The specs of the
/// scenarios are written there by the recipes as the model grows.
const PLANNED: [&str; 4] = ["product/", "specs/", "docs/", "tests/product/"];

/// The folder of the records, which are the engine's.
const RECORDS: &str = "runs/";

/// The app's generated page of `docs/`, which tells nobody why.
const WIKI: &str = "docs/wiki.md";

/// How a phase went.
#[derive(Debug)]
pub(crate) enum Outcome {
    /// It passed.
    Passed {
        /// The digest of the tree the checks ran on.
        tree: String,
        /// The hash of what the change promises.
        promise: String,
        /// What held.
        proofs: Vec<String>,
    },
    /// It did not, for these reasons.
    Held(Vec<String>),
}

/// Runs the checks of `phase`, which `run` is at, on the app at `root`.
/// `because` says why no document changed.
///
/// # Errors
///
/// What git, the specs and the files return. A check that is red is a
/// reason, not an error.
pub(crate) fn judge(
    root: &Path,
    run: &Run,
    phase: Phase,
    because: Option<&str>,
) -> Result<Outcome, Error> {
    let before = git::tree(root)?;
    if phase > Phase::Code && run.tree() != Some(before.as_str()) {
        return Ok(Outcome::Held(vec![
            "the app is not as code passed on it; `ignibyte wf reopen code --because <why>`, or \
             put it back"
                .to_owned(),
        ]));
    }
    let mut reasons = Vec::new();
    let proofs = match phase {
        Phase::Plan => plan(root, run, &mut reasons)?,
        Phase::Code => code(root, &mut reasons),
        Phase::Test => test(root, run, &mut reasons)?,
        Phase::Document => document(root, run, because, &mut reasons)?,
        Phase::Complete => complete(root, run, &mut reasons)?,
    };
    if reasons.is_empty() && git::tree(root)? != before {
        reasons.push("the app changed while the checks ran; pass it again".to_owned());
    }
    if !reasons.is_empty() {
        return Ok(Outcome::Held(reasons));
    }
    let promise = specs::promise(root, run.name())?.hash;
    if phase > Phase::Plan && run.promise() != Some(promise.as_str()) {
        return Ok(Outcome::Held(vec![
            "the spec no longer promises what was planned; `ignibyte wf reopen plan --because \
             <why>`, or put it back"
                .to_owned(),
        ]));
    }
    Ok(Outcome::Passed {
        tree: before,
        promise,
        proofs,
    })
}

/// Plan: the spec is there, open and current, and nothing is built yet.
fn plan(root: &Path, run: &Run, reasons: &mut Vec<String>) -> Result<Vec<String>, Error> {
    match specs::state(root, run.name())? {
        None => reasons.push(format!(
            "the spec is not written: `ignibyte make:spec {} --intent <text> --capability <name>`",
            run.name()
        )),
        Some(State::Done) => {
            reasons.push("the spec is done; a new change has a new one".to_owned());
        }
        Some(State::Open) => {
            if let Err(error) = entity::regenerate(root, Drops::Refused, None, Mode::Check) {
                reasons.push(error.to_string());
            }
        }
    }
    // A plan that is opened again has code beside it.
    if !run.planned() {
        reasons.extend(
            git::changed(root, run.base())?
                .iter()
                .filter(|path| {
                    git::counted(path) && !PLANNED.iter().any(|folder| path.starts_with(folder))
                })
                .map(|path| format!("{path} is changed, and the plan has not passed")),
        );
    }
    Ok(vec!["check:generated".to_owned()])
}

/// Code: every check but the scenarios.
fn code(root: &Path, reasons: &mut Vec<String>) -> Vec<String> {
    let judged = check::judged(root, Scope::Static);
    reasons.extend(judged.red.iter().map(|name| format!("check:{name} is red")));
    judged
        .green
        .iter()
        .map(|name| format!("check:{name}"))
        .collect()
}

/// Test: the scenarios, each of which the model tells. They prove each
/// requirement the checks of code did not.
fn test(root: &Path, run: &Run, reasons: &mut Vec<String>) -> Result<Vec<String>, Error> {
    match scenarios::run(root) {
        Ok(lines) => {
            for line in lines {
                println!("{line}");
            }
        }
        Err(error) => reasons.push(format!("the scenarios are red: {error}")),
    }
    Ok(specs::promise(root, run.name())?.proofs)
}

/// Document: something a reader reads changed, or the run says why not.
fn document(
    root: &Path,
    run: &Run,
    because: Option<&str>,
    reasons: &mut Vec<String>,
) -> Result<Vec<String>, Error> {
    let written: Vec<String> = git::changed(root, run.base())?
        .into_iter()
        .filter(|path| !git::counted(path) && path != WIKI)
        .filter(|path| !path.starts_with("specs/") && !path.starts_with(RECORDS))
        .collect();
    if !written.is_empty() {
        return Ok(written);
    }
    if let Some(because) = because {
        return Ok(vec![format!("no document: {because}")]);
    }
    reasons.push(
        "no file of `docs/` (the generated wiki aside) and no `README.md` changed; write what a \
         reader needs, or say why nothing is with `--because <why>`"
            .to_owned(),
    );
    Ok(Vec::new())
}

/// Complete: the spec is done, and every check of code holds on the app as
/// it will be committed.
fn complete(root: &Path, run: &Run, reasons: &mut Vec<String>) -> Result<Vec<String>, Error> {
    specs::set(root, run.name(), State::Done)?;
    Ok(code(root, reasons))
}

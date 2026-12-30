//! What each phase passes on. The engine runs every check here itself: no
//! command takes a result from its caller.

use std::fs;
use std::path::Path;

use rustal_wf::Area;
use rustal_wf::GAPS;
use rustal_wf::Phase;
use rustal_wf::Run;

use crate::audit;
use crate::check;
use crate::check::Scope;
use crate::engine::Mode;
use crate::entity;
use crate::entity::Drops;
use crate::error::Error;
use crate::explain;
use crate::explain::Depth;
use crate::explain::Owed;
use crate::explain::Verdict;
use crate::knowledge;
use crate::scenarios;
use crate::specs;
use crate::specs::State;
use crate::trace;
use crate::workflow::git;
use crate::workflow::pack;
use crate::workflow::replay;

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
    let mut pages = Verdict::default();
    if phase > Phase::Plan {
        pages = explain::verdict(root, Depth::Whole)?;
        reasons.extend(owing(&pages));
        // The phases after code take minutes, and none can pass so.
        if phase > Phase::Code && !reasons.is_empty() {
            return Ok(Outcome::Held(reasons));
        }
    }
    let mut proofs = match phase {
        Phase::Plan => {
            let mut proofs = plan(root, run, &mut reasons)?;
            if specs::state(root, run.name())? == Some(State::Open) {
                proofs.extend(rested(root, phase, &mut reasons)?);
            }
            proofs
        }
        Phase::Code => {
            measured(root, run, &mut reasons)?;
            let mut proofs = code(root, &mut reasons);
            proofs.extend(rested(root, phase, &mut reasons)?);
            proofs
        }
        Phase::Test => test(root, run, &mut reasons)?,
        Phase::Document => document(root, run, because, &mut reasons)?,
        Phase::Complete => {
            let mut proofs = complete(root, run, &mut reasons)?;
            proofs.extend(rested(root, phase, &mut reasons)?);
            proofs
        }
    };
    match phase {
        Phase::Code | Phase::Complete => proofs.extend(pages.owes),
        Phase::Document => {
            for section in &pages.rewritten {
                println!("says something new: {section}");
            }
            proofs.extend(pages.rewritten);
        }
        Phase::Plan | Phase::Test => {}
    }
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

/// Holds the plan at `phase` to what it rests on. What each decision rests on is said by
/// `ignibyte wf status`, which a pass ends with.
fn rested(root: &Path, phase: Phase, reasons: &mut Vec<String>) -> Result<Vec<String>, Error> {
    let verdict = knowledge::judge(root, phase)?;
    reasons.extend(verdict.reasons);
    Ok(verdict.proofs)
}

/// What `pages` owe, as a reason of its own; none when they owe nothing.
fn owing(pages: &Verdict) -> Option<String> {
    let owed: Vec<String> = pages.owed.iter().map(Owed::kept).collect();
    (!owed.is_empty()).then(|| {
        format!(
            "the pages of `docs/` are owed {}, and nothing waives one; `ignibyte wiki check` says \
             how each is mended:\n    {}",
            explain::counted(owed.len(), "update"),
            owed.join("\n    ")
        )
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
            let open = specs::unanswered(root, run.name())?;
            if !open.is_empty() {
                reasons.push(format!(
                    "the spec leaves questions open; {}:\n    {}",
                    specs::ANSWERING,
                    open.join("\n    ")
                ));
            }
            reasons.extend(untold(root, run.base())?);
        }
    }
    // A plan that is opened again has code beside it.
    if !run.planned() {
        let built: Vec<String> = git::changed(root, run.base())?
            .into_iter()
            .filter(|path| matches!(Area::of(path), Area::App | Area::Ruler))
            .collect();
        let replay = replay::replay(root, run.base(), &built)?;
        reasons.extend(replay.missing.iter().map(|path| {
            format!(
                "{path} is missing: `ignibyte regenerate` writes that migration on the run's base"
            )
        }));
        for path in &built {
            let is_measured = Area::of(path) == Area::Ruler;
            // The hooks tell what came back, so an app may get them in its run.
            let is_hook = is_measured
                && specs::measures(root, run.name(), path)?
                && pack::writes(root, path)?;
            if is_hook {
                continue;
            }
            if !replay.taken.contains(path) {
                reasons.push(format!("{path} is changed, and the plan has not passed"));
            } else if is_measured && !specs::measures(root, run.name(), path)? {
                reasons.push(format!(
                    "{path} measures the change, and this `ignibyte` writes it anew; name it in \
                     the spec's `rulers`"
                ));
            }
        }
    }
    Ok(vec!["check:generated".to_owned()])
}

/// A line for each thing the app has that the model leaves out, now and as the
/// commit `base` has it. `check:trace` would be red for it once the plan is
/// closed.
///
/// # Errors
///
/// What git, the surface and the model return.
fn untold(root: &Path, base: &str) -> Result<Vec<String>, Error> {
    let folder = git::scratch(root)?.join(format!("model-{}", std::process::id()));
    let outcome =
        git::copy(root, base, &["product"], &folder).and_then(|()| trace::unplanned(root, &folder));
    let _ = fs::remove_dir_all(&folder);
    outcome
}

/// Code, first: each ruler that changed is one the spec names.
fn measured(root: &Path, run: &Run, reasons: &mut Vec<String>) -> Result<(), Error> {
    for path in git::changed(root, run.base())? {
        if Area::of(&path) == Area::Ruler && !specs::measures(root, run.name(), &path)? {
            reasons.push(format!(
                "{path} measures the change, and is changed; put it back, or `ignibyte wf reopen \
                 plan --because <why>` and name it in the spec's `rulers`"
            ));
        }
    }
    Ok(())
}

/// Code: every check but the scenarios and the audit.
fn code(root: &Path, reasons: &mut Vec<String>) -> Vec<String> {
    let judged = check::judged(root, Scope::Static);
    reasons.extend(judged.red.iter().map(|name| format!("check:{name} is red")));
    judged
        .green
        .iter()
        .map(|name| format!("check:{name}"))
        .collect()
}

/// Test: the scenarios, each of which the model tells, and the audit of the
/// app's pages. They prove each
/// requirement the checks of code did not.
fn test(root: &Path, run: &Run, reasons: &mut Vec<String>) -> Result<Vec<String>, Error> {
    match scenarios::run(root, &[], None) {
        Ok(lines) => {
            for line in lines {
                println!("{line}");
            }
        }
        Err(error) => reasons.push(format!("the scenarios are red: {error}")),
    }
    match audit::run(root) {
        Ok(lines) => {
            for line in lines {
                println!("{line}");
            }
        }
        Err(error) => reasons.push(format!("the audit is red: {error}")),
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
        .filter(|path| Area::of(path) == Area::Prose && path != WIKI && path != GAPS)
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

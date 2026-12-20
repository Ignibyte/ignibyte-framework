//! What each phase passes on. The engine runs every check here itself: no
//! command takes a result from its caller.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use rustal_wf::Area;
use rustal_wf::GAPS;
use rustal_wf::Phase;
use rustal_wf::Run;

use crate::audit;
use crate::check;
use crate::check::Scope;
use crate::engine;
use crate::engine::Mode;
use crate::entity;
use crate::entity::Drops;
use crate::error::Error;
use crate::scenarios;
use crate::specs;
use crate::specs::State;
use crate::trace;
use crate::workflow::git;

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
        Phase::Code => {
            measured(root, run, &mut reasons)?;
            code(root, &mut reasons)
        }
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
        let current = regenerated(root, run.base(), &built)?;
        for path in &built {
            if !current.contains(path) {
                reasons.push(format!("{path} is changed, and the plan has not passed"));
            } else if Area::of(path) == Area::Ruler && !specs::measures(root, run.name(), path)? {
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
    let folder = git::folder(root)?.join(format!("ignibyte-model-{}", std::process::id()));
    let outcome =
        git::copy(root, base, &["product"], &folder).and_then(|()| trace::unplanned(root, &folder));
    let _ = fs::remove_dir_all(&folder);
    outcome
}

/// Those of `paths` that are what this `ignibyte` writes in the app as the
/// commit `base` has it. An app an older one made is brought up to date so:
/// nothing of the change is in them, since `base` holds none of it.
///
/// # Errors
///
/// What git and the files return. An app that cannot be regenerated at `base`
/// has none.
pub(crate) fn regenerated(
    root: &Path,
    base: &str,
    paths: &[String],
) -> Result<BTreeSet<String>, Error> {
    if paths.is_empty() {
        return Ok(BTreeSet::new());
    }
    let folder = git::folder(root)?.join(format!("ignibyte-base-{}", std::process::id()));
    let outcome = git::copy(root, base, &["."], &folder)
        .and_then(|()| same_once_regenerated(root, &folder, paths));
    let _ = fs::remove_dir_all(&folder);
    outcome
}

/// Those of `paths` that are in the app at `root` as `ignibyte regenerate`
/// leaves them in `folder`, a copy of it.
fn same_once_regenerated(
    root: &Path,
    folder: &Path,
    paths: &[String],
) -> Result<BTreeSet<String>, Error> {
    let mut out = BTreeSet::new();
    if entity::regenerate(folder, Drops::Refused, None, Mode::Write).is_err() {
        return Ok(out);
    }
    for path in paths {
        let wanted = engine::read(&folder.join(path))?;
        if wanted.is_some() && engine::read(&root.join(path))? == wanted {
            out.insert(path.clone());
        }
    }
    Ok(out)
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

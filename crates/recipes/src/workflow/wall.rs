//! `ignibyte wf wall`: holds commits to the records they carry.
//!
//! A hook judges what is about to happen on a machine it runs on. The wall
//! reads what did happen out of git, so it holds wherever the history goes:
//! before a push, and in a job on a machine the agent does not own. It
//! believes nothing but the commit: the working tree is not read.

use std::fs;
use std::path::Path;

use rustal_wf::Area;
use rustal_wf::Counting;
use rustal_wf::Run;
use rustal_wf::Standing;

use crate::engine;
use crate::error::Error;
use crate::explain;
use crate::knowledge;
use crate::specs;
use crate::specs::State;
use crate::wiki;
use crate::workflow::git;
use crate::workflow::git::Listing;
use crate::workflow::review;
use crate::workflow::store;

/// The folders a commit's evidence is in.
const EVIDENCE: [&str; 2] = [store::RUNS, "specs"];

/// How much of a commit's hash a line shows.
const SHORT: usize = 12;

/// Holds the commit `commit` of the app at `root`, or each one after `since`
/// up to it, and answers a line for each.
///
/// # Errors
///
/// [`Error::Refused`] naming the first commit that does not hold and why,
/// and when git has no such commit or not the whole history.
pub(crate) fn wall(root: &Path, commit: &str, since: Option<&str>) -> Result<Vec<String>, Error> {
    let mut out = Vec::new();
    for commit in git::commits(root, commit, since)? {
        let short = commit.get(..SHORT).unwrap_or(&commit);
        let said = held(root, &commit)
            .map_err(|error| Error::Refused(format!("{short} does not hold: {error}")))?;
        out.push(format!("{short} {said}"));
    }
    if out.is_empty() {
        out.push("there is no commit to hold".to_owned());
    }
    Ok(out)
}

/// Holds one commit, and says what it is.
fn held(root: &Path, commit: &str) -> Result<String, Error> {
    let Some(parent) = git::parent(root, commit)? else {
        return Ok("is the app's first commit".to_owned());
    };
    compared(root, commit, &parent)
}

/// Holds `tree`, what a commit after `parent` would be made of, as [`wall`]
/// holds one that was made.
///
/// # Errors
///
/// [`Error::Refused`] saying why it does not hold.
pub(crate) fn proposed(root: &Path, tree: &str, parent: &str) -> Result<(), Error> {
    compared(root, tree, parent).map(|_| ())
}

/// Judges `commit`, a commit or a tree, against its `parent`.
fn compared(root: &Path, commit: &str, parent: &str) -> Result<String, Error> {
    let folder = git::scratch(root)?.join(format!("wall-{}", std::process::id()));
    let folders = [&EVIDENCE[..], &wiki::FOLDERS].concat();
    let outcome = git::copy(root, commit, &folders, &folder)
        .and_then(|()| judged(root, &folder, commit, parent));
    let _ = fs::remove_dir_all(&folder);
    outcome
}

/// Judges `commit`, whose evidence is in `folder`, against its `parent`.
fn judged(root: &Path, folder: &Path, commit: &str, parent: &str) -> Result<String, Error> {
    let mut records = Vec::new();
    for path in git::files(root, parent, &[store::RUNS])? {
        let before = git::text(root, parent, &path)?;
        let now = engine::read(&folder.join(&path))?.unwrap_or_default();
        if !now.starts_with(&before) {
            return Err(Error::Refused(format!(
                "{path} lost a line it had: a record only grows"
            )));
        }
        records.push(before);
    }
    let runs = store::all(folder)?;
    review::whole(folder, &runs)?;
    let tree = git::listing_of(root, commit)?;
    let was = git::listing_of(root, parent)?;
    // A commit of prose alone may take the revision or a guide away, or edit one.
    let digest = tree.digest(Counting::Now);
    wiki::held(folder, &digest, &wiki::Was::of(root, Some(parent))?)?;
    if digest == was.digest(Counting::Now) {
        explain::held(root, parent, commit, None, &records)?;
        return Ok("changes nothing of the app".to_owned());
    }
    let Some(run) = made(root, folder, parent, &tree)? else {
        let open = runs
            .iter()
            .find_map(|run| match run.standing() {
                Standing::At(phase) => Some(format!("; the run `{}` is at `{phase}`", run.name())),
                Standing::Completed | Standing::Abandoned => None,
            })
            .unwrap_or_default();
        return Err(Error::Refused(format!(
            "the app differs from the commit before, and no completed run made it what it is{open}"
        )));
    };
    let name = run.name();
    if specs::state(folder, name)? != Some(State::Done) {
        return Err(Error::Refused(format!("the spec `{name}` is not done")));
    }
    if Some(specs::promise(folder, name)?.hash.as_str()) != run.promise() {
        return Err(Error::Refused(format!(
            "the spec `{name}` is not the one the run was planned with"
        )));
    }
    for path in git::between(root, parent, commit)? {
        if Area::of(&path) == Area::Ruler && !specs::measures(folder, name, &path)? {
            return Err(Error::Refused(format!(
                "{path} measures the app and is changed, and the spec `{name}` does not name it \
                 in `rulers`"
            )));
        }
    }
    let log = store::load(folder, name)?;
    review::held(folder, &run, &log, &tree)?;
    explain::held(root, parent, commit, Some(&log), &records)?;
    if let Some(plan) = specs::plan(folder, name)? {
        knowledge::held(root, commit, run.base(), &log, &plan.decisions)?;
    }
    Ok(format!("is the run `{name}`, complete"))
}

/// The completed run that made `tree` out of the commit `parent`, from the
/// records in `folder`; none when no run did. A run the parent already has
/// as it is made another commit, not this one.
///
/// A record does not say which rule its digest was taken by, so each is tried.
/// One rule is held to the whole of it: the tree code passed on, and what the
/// run began from.
///
/// # Errors
///
/// What [`store::all`] returns, and [`Error::Refused`] when git fails.
pub(crate) fn made(
    root: &Path,
    folder: &Path,
    parent: &str,
    tree: &Listing,
) -> Result<Option<Run>, Error> {
    let was = git::listing_of(root, parent)?;
    let rules = Counting::ALL.map(|rule| (rule, tree.digest(rule), was.digest(rule)));
    let told = git::files(root, parent, &[store::RUNS])?;
    for run in store::all(folder)? {
        let passed: Vec<_> = rules
            .iter()
            .filter(|(_, tree, _)| run.tree() == Some(tree))
            .collect();
        if run.standing() != Standing::Completed || passed.is_empty() {
            continue;
        }
        let path = store::path(run.name());
        let old = told.contains(&path)
            && engine::read(&folder.join(&path))?.as_deref()
                == Some(git::text(root, parent, &path)?.as_str());
        // A commit of prose may come between, so it is the trees that agree.
        let from = git::listing_of(root, run.base()).is_ok_and(|from| {
            passed
                .iter()
                .any(|(rule, _, was)| from.digest(*rule) == *was)
        });
        if !old && from {
            return Ok(Some(run));
        }
    }
    Ok(None)
}

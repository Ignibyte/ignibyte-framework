//! Holds the pages of a commit to its files, from git alone: one that was made,
//! or the one that what is staged would make.

use std::path::Path;

use rustal_wf::Event;
use rustal_wf::Log;
use rustal_wf::Phase;

use crate::error::Error;
use crate::explain::judge;
use crate::explain::judge::Case;
use crate::explain::judge::Owed;
use crate::explain::state;
use crate::workflow::git;

/// The check of `ignibyte check` that holds the pages.
pub(crate) const CHECK: &str = "wiki";

/// What stands before a file, among what a pass keeps, that the run's commit
/// must explain. A commit is judged with no recipe at hand, so the pass, which
/// asks the recipes what is theirs, says it.
const OWES: &str = "wiki:owes ";

/// The file `path`, as a pass keeps that the run's commit must explain it.
pub(super) fn owes(path: &str) -> String {
    format!("{OWES}{path}")
}

/// Holds the pages of `tree`, a commit or what one would be made of, whose
/// commit before is `parent`. `run` is the run that made it, with its record;
/// none when it changes nothing of the app. `before` has the records `parent`
/// holds.
///
/// # Errors
///
/// [`Error::Refused`] saying each thing that is owed, and what git returns.
pub(crate) fn held(
    root: &Path,
    parent: &str,
    tree: &str,
    run: Option<&Log>,
    before: &[String],
) -> Result<(), Error> {
    let base = state::sight(root, &git::listing_of(root, parent)?)?;
    let now = state::sight(root, &git::listing_of(root, tree)?)?;
    let kept: &[String] = run.map(completed).unwrap_or_default();
    let is_adopted = base.sections().next().is_some() || before.iter().any(|record| adopts(record));
    if run.is_some() && is_adopted && !kept.contains(&format!("check:{CHECK}")) {
        return Err(Error::Refused(format!(
            "the app's pages are held to its files, and the run passed without `check:{CHECK}`; \
             an older `ignibyte` made it"
        )));
    }
    let moments = judge::moments(run.map(Log::events).unwrap_or_default());
    let case = Case {
        base: &base,
        moments: &moments,
        now: &now,
    };
    let asked: Vec<String> = kept
        .iter()
        .filter_map(|proof| proof.strip_prefix(OWES))
        .map(str::to_owned)
        .collect();
    let mut owed = case.owed();
    owed.extend(case.bare(&asked));
    if owed.is_empty() {
        return Ok(());
    }
    let lines: Vec<String> = owed.iter().flat_map(Owed::lines).collect();
    Err(Error::Refused(format!(
        "its pages of `docs/` are not of its files:\n  {}",
        lines.join("\n  ")
    )))
}

/// What the run of `log` was last completed on; nothing when it is not.
fn completed(log: &Log) -> &[String] {
    log.events()
        .iter()
        .rev()
        .find_map(|(_, event)| match event {
            Event::Passed {
                phase: Phase::Complete,
                proofs,
                ..
            } => Some(proofs.as_slice()),
            _ => None,
        })
        .unwrap_or_default()
}

/// Whether `record`, a run's text, is of one completed with its pages held.
pub(super) fn adopts(record: &str) -> bool {
    // A record that does not read is the wall's to refuse.
    Log::read(record).is_ok_and(|log| completed(&log).contains(&format!("check:{CHECK}")))
}

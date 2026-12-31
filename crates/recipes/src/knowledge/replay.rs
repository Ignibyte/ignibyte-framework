//! What a commit shows of the sources its change rests on, from git alone. That a page
//! came back is what a client's hooks told when it did: the record attests it, and
//! nothing here can say it again.

use std::path::Path;

use rustal_wf::Event;
use rustal_wf::Log;
use rustal_wf::Standpoint;

use crate::error::Error;
use crate::knowledge::address::Address;
use crate::knowledge::decision::Decision;
use crate::knowledge::drafts;
use crate::knowledge::judge;
use crate::knowledge::open;
use crate::knowledge::source::Tree;

/// Holds the decisions of a completed run to what they cite: each passage is, in the
/// commit the run began from or in `commit`, what it was when it was decided on, and
/// came back before. `log` is the run's record.
///
/// # Errors
///
/// [`Error::Refused`] naming the first that does not hold, and what git returns.
pub(crate) fn held(
    root: &Path,
    commit: &str,
    base: &str,
    log: &Log,
    decisions: &[Decision],
) -> Result<(), Error> {
    let events = open::since(log.events());
    let kept = judge::planned(events);
    // A run from before sources were judged promised none.
    if !kept.iter().any(|proof| proof == judge::PROOF) {
        return Ok(());
    }
    let kept: Vec<Vec<&str>> = kept
        .iter()
        .filter_map(|proof| proof.strip_prefix(judge::SOURCE))
        .map(|proof| proof.splitn(4, ' ').collect())
        .collect();
    let base = Tree::of(root, base)?;
    let now = Tree::of(root, commit)?;
    let before = planned_events(events);
    let instants = judge::instants(before);
    for decision in decisions {
        let place = decision.place();
        for address in decision.sources() {
            let name = address.to_string();
            let own = kept.iter().find(
                |one| matches!(one.as_slice(), [of, _, _, at] if *of == place && *at == name),
            );
            let Some([_, _, hash, _]) = own.map(Vec::as_slice) else {
                return Err(Error::Refused(format!(
                    "the plan that passed did not rest `{place}` on {name}"
                )));
            };
            // What a recipe says is this `ignibyte`'s, and no commit holds it.
            if !matches!(address, Address::Recipe(_)) {
                let is_there = [&now, &base].into_iter().any(|tree| {
                    let found = tree.find(&address);
                    found.is_ok_and(|found| found.hash(&address) == **hash)
                });
                if !is_there {
                    return Err(Error::Refused(format!(
                        "`{place}` rests on {name}, which says something else than what was \
                         decided on, before the change and after it"
                    )));
                }
            }
            let id = drafts::decision(&decision.id);
            let form = decision.revision.to_string();
            if rustal_wf::standpoint(&instants, id.as_str(), &form, &name, hash)
                != Standpoint::Stands
            {
                return Err(Error::Refused(format!(
                    "`{place}` did not follow {name}, by the run's own record"
                )));
            }
        }
    }
    Ok(())
}

/// The `events` up to the last pass of plan.
fn planned_events(events: &[(String, Event)]) -> &[(String, Event)] {
    let end = events.iter().rposition(|(_, event)| {
        matches!(
            event,
            Event::Passed {
                phase: rustal_wf::Phase::Plan,
                ..
            }
        )
    });
    events.get(..end.unwrap_or(events.len())).unwrap_or(events)
}

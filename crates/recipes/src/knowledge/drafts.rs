//! What a run has drafted of its plan: the decisions of its spec, the scenarios it
//! adds or changes, and the things the app did not have.

use std::path::Path;

use rustal_wf::Draft;
use rustal_wf::Phase;
use serde::Deserialize as _;

use crate::engine;
use crate::error::Error;
use crate::knowledge::address::Address;
use crate::knowledge::decision::Decision;
use crate::knowledge::open;
use crate::knowledge::open::Open;
use crate::knowledge::scope;
use crate::knowledge::scope::Sources;
use crate::knowledge::source::Found;
use crate::specs;

/// The form of a thing that was not there before.
pub(crate) const MADE: &str = "made";

/// What a decision is called among drafts.
pub(crate) fn decision(id: &str) -> String {
    format!("decision:{id}")
}

/// The drafts there are now of the run `open`. What does not read yet is no draft.
///
/// # Errors
///
/// [`Error::Io`] when the spec's file cannot be read.
pub(super) fn present(root: &Path, open: &Open, sources: &Sources) -> Result<Vec<Draft>, Error> {
    let text = engine::read(&root.join(specs::path(open.run.name())))?.unwrap_or_default();
    let spec: toml::Table = toml::from_str(&text).unwrap_or_default();
    let decisions = spec.get("decision").and_then(toml::Value::as_array);
    let decisions: Vec<Decision> = decisions
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter_map(|one| Decision::deserialize(one.clone()).ok())
        .collect();
    let mut out: Vec<Draft> = decisions
        .iter()
        .map(|one| Draft {
            name: decision(&one.id),
            form: one.revision.to_string(),
            hash: rustal_wf::digest(&one.text()),
        })
        .collect();
    let mut things = scope::drafted(sources).unwrap_or_default();
    // A thing of the app is made once the plan passed. One that is there while the run
    // plans, and was not when it began, tells whether its absence was known in time.
    if open.phase == Phase::Plan {
        let named = open::asked(open.events()).into_iter();
        let named = named.chain(decisions.iter().flat_map(Decision::sources));
        let others = named.filter(|one| !one.is_model());
        for address in others {
            if !things.contains(&address) {
                things.push(address);
            }
        }
    }
    for address in things {
        let (Ok(now), Ok(base)) = (sources.now.find(&address), sources.base.find(&address)) else {
            continue;
        };
        let hash = now.hash(&address);
        if matches!(address, Address::Scenario(..)) {
            out.push(Draft {
                name: address.to_string(),
                form: hash,
                hash: String::new(),
            });
        } else if matches!((&base, &now), (Found::Absent(_), Found::Here(_))) {
            out.push(Draft {
                name: address.to_string(),
                form: MADE.to_owned(),
                hash,
            });
        }
    }
    Ok(out)
}

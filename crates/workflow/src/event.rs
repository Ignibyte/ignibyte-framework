//! What can happen in a run.

use serde::Deserialize;
use serde::Serialize;

use crate::phase::Phase;

/// One thing that happened in a run, as its record holds it.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(tag = "event", rename_all = "lowercase")]
#[non_exhaustive]
pub enum Event {
    /// The run began.
    Begun {
        /// Its name, which is its spec's.
        run: String,
        /// The commit it began from.
        base: String,
    },
    /// A phase passed.
    Passed {
        /// The phase.
        phase: Phase,
        /// The digest of the app's tree the checks ran on.
        tree: String,
        /// The hash of the spec's record: what the change promises.
        promise: String,
        /// The checks that held.
        proofs: Vec<String>,
    },
    /// A phase was tried and did not pass.
    Held {
        /// The phase.
        phase: Phase,
        /// Why, one line each.
        reasons: Vec<String>,
    },
    /// The run went back to an earlier phase.
    Reopened {
        /// The phase it went back to.
        phase: Phase,
        /// Why.
        because: String,
    },
    /// Something worth keeping was written down.
    Noted {
        /// The note.
        note: String,
    },
    /// The run ended unfinished.
    Abandoned {
        /// Why.
        because: String,
    },
}

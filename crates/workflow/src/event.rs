//! What can happen in a run.

use serde::Deserialize;
use serde::Serialize;

use crate::phase::Phase;

/// What a part of a page said, its layout aside.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct Said {
    /// The page, by its path in the app.
    pub page: String,
    /// A digest of each statement and of each run of words that was new there.
    /// What an agent writes and takes out again is in no record.
    pub marks: Vec<String>,
}

/// What a file held.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct Held {
    /// The file, by its path in the app.
    pub path: String,
    /// The hash git gives what it held; none when it was not there.
    pub hash: Option<String>,
}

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
    /// The pages of `docs/` said something for the first time. It moves no run:
    /// it is kept so that what they said is never taken for words on files that
    /// changed later.
    Explained {
        /// Each part of a page that said something new, with the marks of it.
        says: Vec<Said>,
        /// Each file a page may explain that is not as the moment before had
        /// it.
        files: Vec<Held>,
    },
    /// The run ended unfinished.
    Abandoned {
        /// Why.
        because: String,
    },
}

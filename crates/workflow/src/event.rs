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

/// Which piece of a passage this is, when it is longer than a page.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct Piece {
    /// Its place, from 1.
    pub nth: usize,
    /// How many there are.
    pub of: usize,
}

/// A passage of the app, by its address and never its text.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct Passage {
    /// Its address: `entity:Locker/deposit`.
    pub address: String,
    /// The digest of the whole of it.
    pub hash: String,
    /// Whether it is as the commit the run began from has it, and no longer as the
    /// app does.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_past: bool,
    /// The piece; none when it is whole.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub piece: Option<Piece>,
}

/// A draft of a plan, in the form it was seen in.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct Draft {
    /// What it is: `decision:deposit-floor`, or the address of what it writes.
    pub name: String,
    /// The form: a decision's revision, or a digest.
    pub form: String,
    /// The digest of all it says.
    pub hash: String,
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
    /// Passages of the app were asked for and printed. It moves no run, and neither do
    /// the two after it: they show what the plan's decisions followed.
    Read {
        /// The addresses that were asked for: the scope the run declares.
        asked: Vec<String>,
        /// The passages, those they lead to among them.
        passages: Vec<Passage>,
    },
    /// A page came back whole to the agent that asked for it, by its client's hooks.
    Returned {
        /// The page's reading. One that is told of twice was named twice, and is void.
        reading: String,
        /// The sitting it came back to: a digest of the session, the agent and what
        /// last cut its context.
        sitting: String,
        /// Digests of the call that read it and of the one that named it.
        calls: Vec<String>,
        /// The passages on it.
        passages: Vec<Passage>,
    },
    /// Drafts of the plan were seen in a form for the first time.
    Decided {
        /// The sitting whose call wrote them; none when no one sitting's did.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sitting: Option<String>,
        /// The drafts.
        drafts: Vec<Draft>,
    },
    /// The run ended unfinished.
    Abandoned {
        /// Why.
        because: String,
    },
}

//! When a request may begin, when it is over, and what the files alone can settle. It does no I/O
//! and imports nothing, and Kani proves it (`crates/proofs/src/ledger.rs`).

/// What is kept of the request with an id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kept {
    /// Nothing: the id is new.
    Nothing,
    /// It began, and a program of it still runs.
    Running,
    /// It began, none of it runs, and nobody knows what came of it.
    Open,
    /// What came of it is known.
    Closed,
}

/// What else began in the same project, and is not over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Beside {
    /// Nothing.
    Nothing,
    /// Another request, of which a program still runs.
    Running,
    /// Another request, and nobody knows what came of it.
    Open,
}

/// What becomes of a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Next {
    /// It begins.
    Begin,
    /// What came of it is said again, and nothing is started.
    Repeat,
    /// It is refused while a program runs.
    Busy,
    /// It is refused, for the id is another request's.
    Taken,
    /// It is refused until what is open is settled.
    Unsettled,
}

/// What becomes of a request that may write, by what is kept of its id, whether that is of the
/// same inputs, and what else is there.
#[must_use]
pub(crate) const fn next(kept: Kept, is_same: bool, beside: Beside) -> Next {
    match (kept, beside) {
        (Kept::Nothing, Beside::Nothing) => Next::Begin,
        (Kept::Nothing, Beside::Running) => Next::Busy,
        (Kept::Nothing, Beside::Open) => Next::Unsettled,
        _ if !is_same => Next::Taken,
        (Kept::Closed, _) => Next::Repeat,
        (Kept::Running, _) => Next::Busy,
        (Kept::Open, _) => Next::Unsettled,
    }
}

/// What a whole answer says: one of this request and of this project, that agrees with itself and
/// with how the program ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Said {
    /// It was done.
    Done,
    /// It was not: nothing was written, and no program of a release was started.
    Untouched,
    /// It failed.
    Failed,
    /// It failed, and left a new project that is not whole.
    Half,
}

/// What a whole answer says of the programs that it started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Programs {
    /// It names none.
    Unnamed,
    /// Each ended by itself.
    Ended,
    /// A signal ended one.
    Cut,
}

/// What is known of a request once the program that was asked has ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Ended {
    /// What its answer says. None when it has none that is whole.
    pub(crate) said: Option<Said>,
    /// What it says of its programs.
    pub(crate) programs: Programs,
}

/// What came of a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// It was done.
    Done,
    /// Nothing of it was.
    NotDone,
    /// It failed, its programs ended by themselves, and its answer says how far it came.
    Failed,
    /// Nobody knows.
    Uncertain,
}

/// What came of a request that ended so.
#[must_use]
pub(crate) const fn outcome(ended: Ended) -> Outcome {
    match (ended.said, ended.programs) {
        (Some(Said::Done), Programs::Unnamed | Programs::Ended) => Outcome::Done,
        (Some(Said::Untouched), Programs::Unnamed | Programs::Ended) => Outcome::NotDone,
        (Some(Said::Failed), Programs::Ended) => Outcome::Failed,
        (None | Some(_), _) => Outcome::Uncertain,
    }
}

/// How far a request came that is handed to a second process of this command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stage {
    /// It began, and nothing was to be started yet.
    Begun,
    /// Something was about to be started.
    Started,
    /// A process took it.
    Taken,
    /// It has an answer or a settlement.
    Over,
}

/// Whether a request that is handed on is carried out by the one who asks: when it is the very
/// request, with its id, its inputs and the caller that began it, when that caller `runs`, and when
/// nobody took it before. It is kept as taken before anything is done, so it is done once.
#[must_use]
pub(crate) const fn takes(is_same: bool, runs: bool, stage: Stage) -> bool {
    is_same && runs && matches!(stage, Stage::Started)
}

/// What a look settles of a request with no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Look {
    /// Nothing yet, for a program of it still runs.
    Busy,
    /// Nothing was started, so nothing was done.
    NotDone,
    /// Nothing: a person has to say. Files that are as they were say nothing of another place.
    Ask,
}

/// What a look settles, by whether a program `runs` and whether one was ever to be `started`.
#[must_use]
pub(crate) const fn look(runs: bool, started: bool) -> Look {
    match (runs, started) {
        (true, _) => Look::Busy,
        (false, false) => Look::NotDone,
        (false, true) => Look::Ask,
    }
}

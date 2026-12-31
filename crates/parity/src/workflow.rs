//! A run of one change, as two engines may be held to each other by it: `WORKFLOW.md` is
//! the contract, `ignibyte.workflow/1`.
//!
//! [`project`] makes an [`Exchange`] of a native record and what stands beside it, and
//! changes none of them. [`read`] takes one from anywhere and asks the laws of
//! `rustal_wf` of it again, so a seal that lacks a predecessor or mixes two revisions is
//! refused whoever wrote it. That shows an exchange that agrees with itself. Where it came
//! from is shown by [`project::again`] alone, which needs the native record. [`compare`] names where two differ. None says that a
//! comparison passed, and none takes a phase for an inspection.

pub mod compare;
mod held;
pub mod project;
mod word;

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use rustal_wf::How;
use rustal_wf::Phase;
use rustal_wf::Program;
use rustal_wf::Sight;
use serde::Deserialize;
use serde::Serialize;

use crate::error::Error;

/// What an exchange says it is.
pub const FORMAT: &str = "ignibyte.workflow/1";

/// What our engine is called in its manifest.
pub const OURS: &str = "rust";

/// What is said of a thing that the native record does not have.
pub const UNRECORDED: &str = "unrecorded";

/// What is said of who decided a review. No record of this format shows a second person.
pub const UNESTABLISHED: &str = "not established";

/// One run.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Exchange {
    /// What it is, `ignibyte.workflow/1`.
    pub format: String,
    /// The engine, as its manifest names it.
    pub engine: String,
    /// The engine's own commit, after `git:`; or `unrecorded`.
    pub revision: String,
    /// The run's name.
    pub run: String,
    /// The commit of the application it began from, last.
    pub base: String,
    /// Each file it was made of, by its path in the application, with its digest.
    pub sources: BTreeMap<String, String>,
    /// What happened, in order.
    pub transitions: Vec<Transition>,
    /// Each request for a review, in order.
    pub reviews: Vec<Request>,
    /// What each round of tests saw, in order.
    pub observations: Vec<Seen>,
    /// What stands at its end.
    pub seal: Seal,
    /// The digest of all of the above, as it is written with this empty. It binds each part
    /// to the others, and says nothing of who wrote them.
    pub summary: String,
}

/// One line of the native record.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Transition {
    /// Its place, from 1.
    pub nth: usize,
    /// The hash of the native line.
    pub line: String,
    /// When, as the record has it.
    pub at: String,
    /// The engine's own word for it.
    pub native: String,
    /// What it is.
    pub kind: Kind,
    /// The phase it is of; none when it is of none.
    pub phase: Option<Phase>,
    /// Where the run stood after it.
    pub to: String,
    /// The attempt it is in, from 1.
    pub attempt: usize,
    /// The commit the run began from; of a beginning alone.
    pub base: Option<String>,
    /// `sitting:` and the digest of an agent's session, or `unrecorded`.
    pub actor: String,
    /// The tree it is of, by its digest.
    pub tree: Option<String>,
    /// What was promised, by its digest.
    pub promise: Option<String>,
    /// What held or was looked at, by its names. `seen:` and `review:` lead to the line that
    /// a pass of Test or of Complete stands on. What is no name is `withheld:` and a digest.
    pub evidence: Vec<String>,
    /// The digest of the words it gives as a reason. The words stay in the record.
    pub because: Option<String>,
    /// The place of the reopening that voided this pass.
    pub voided: Option<usize>,
}

/// What a transition is, whatever an engine calls it.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// The run began.
    Begun,
    /// A phase passed its checks.
    Passed,
    /// A phase was tried, and did not.
    Held,
    /// The run went back.
    Reopened,
    /// The run ended unfinished.
    Abandoned,
    /// Anything that moves no run.
    Other,
}

/// A request for a review, and what was decided.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    /// The hash of the native line that asked.
    pub line: String,
    /// Its name.
    pub name: String,
    /// What it is of.
    pub sight: Sight<String>,
    /// The decision; none when it was interrupted.
    pub decision: Option<Decision>,
    /// Whether it is still of the run as it stands: of its last attempt, its tree and
    /// its promise, and the last request there is.
    pub is_current: bool,
}

/// What somebody decided.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Decision {
    /// The hash of the native line.
    pub line: String,
    /// The name of the request it is of.
    pub request: String,
    /// Whether what was looked at is accepted.
    pub is_accepted: bool,
    /// The digest of who is named.
    pub by: String,
    /// How that is known.
    pub how: How,
    /// The digest of the reason.
    pub because: String,
}

/// What a round of tests saw.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Seen {
    /// The hash of the native line.
    pub line: String,
    /// The attempt.
    pub attempt: usize,
    /// The tree it ran on.
    pub tree: String,
    /// What was promised.
    pub promise: String,
    /// The programs that took part.
    pub programs: Vec<Program>,
    /// Each thing that was tried.
    pub tried: Vec<Tried>,
}

/// One thing that was tried.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Tried {
    /// Its name, which no other of its round has.
    pub name: String,
    /// Whether it held.
    pub held: bool,
}

/// What a pass names of the lines that stand beside the record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Link {
    /// The round of tests that a pass of Test stands on.
    Seen,
    /// The decision that a pass of Complete stands on.
    Review,
}

impl Link {
    /// What a name of its kind begins with.
    const fn kind(self) -> &'static str {
        match self {
            Self::Seen => "seen:",
            Self::Review => "review:",
        }
    }

    /// The lines of its kind that `evidence` names.
    fn of(self, evidence: &[String]) -> Vec<String> {
        let lines = evidence
            .iter()
            .filter_map(|one| one.strip_prefix(self.kind()));
        lines.map(str::to_owned).collect()
    }
}

/// What stands at a run's end.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Seal {
    /// `completed`, `abandoned` or `open`.
    pub state: State,
    /// The digest of the native record's last line.
    pub last: String,
    /// What the engine's own checks establish: the places of the passes that stand and name
    /// what they stood on, the earliest phase first.
    pub mechanical: Vec<usize>,
    /// The places of the passes that stand and name nothing, as an older record may have
    /// them. The run moved on by them, and they establish nothing.
    pub unnamed: Vec<usize>,
    /// The line of the tests that stand, or `unrecorded` where the native record names
    /// none, as one from before they were kept.
    pub tests: String,
    /// What a review establishes, and never what a phase does.
    pub inspection: Inspected,
    /// Whether a second person is shown to have looked: `not established`.
    pub independence: String,
}

/// How a run ended.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Every phase passed.
    Completed,
    /// It ended unfinished.
    Abandoned,
    /// It has not ended.
    Open,
}

/// What a run's reviews come to.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Inspected {
    /// None was asked for.
    None,
    /// The last request is of an earlier attempt, tree or promise.
    Stale,
    /// The last request was not decided.
    Waiting,
    /// It was refused.
    Refused,
    /// It was accepted, for the pages it names.
    Accepted,
}

impl Exchange {
    /// It as a file has it.
    ///
    /// # Errors
    ///
    /// [`Error::Failed`] when it is no JSON.
    pub fn text(&self) -> Result<String, Error> {
        serde_json::to_string_pretty(self)
            .map(|text| format!("{text}\n"))
            .map_err(|error| Error::Failed(format!("the exchange is no JSON: {error}")))
    }
}

/// What `exchange` has for its summary when nothing of it was changed since.
///
/// # Errors
///
/// [`Error::Failed`] when it is no JSON.
pub fn summary(exchange: &Exchange) -> Result<String, Error> {
    held::summary(exchange).map_err(Error::Failed)
}

/// The exchange at `path`, which agrees with itself.
///
/// # Errors
///
/// [`Error::Results`] when it cannot be read, or does not agree with itself.
pub fn read(path: &Path) -> Result<Exchange, Error> {
    let fault = |fault: String| Error::Results {
        path: path.to_path_buf(),
        fault,
    };
    let text = std::fs::read_to_string(path).map_err(Error::io("read", path))?;
    let exchange: Exchange = serde_json::from_str(&text)
        .map_err(|error| fault(format!("it is no exchange of a run: {error}")))?;
    held::hold(&exchange).map_err(fault)?;
    Ok(exchange)
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Begun => "begun",
            Self::Passed => "passed",
            Self::Held => "held",
            Self::Reopened => "reopened",
            Self::Abandoned => "abandoned",
            Self::Other => "other",
        })
    }
}

impl fmt::Display for State {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Completed => "completed",
            Self::Abandoned => "abandoned",
            Self::Open => "open",
        })
    }
}

impl fmt::Display for Inspected {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::None => "none",
            Self::Stale => "stale",
            Self::Waiting => "waiting",
            Self::Refused => "refused",
            Self::Accepted => "accepted",
        })
    }
}

impl fmt::Display for Exchange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{}: run {}", self.engine, self.run)?;
        for one in &self.transitions {
            if one.kind == Kind::Other {
                continue;
            }
            let phase = one.phase.map(|phase| format!(" {phase}"));
            let voided = one.voided.map(|nth| format!(", voided by {nth}"));
            writeln!(
                f,
                "{} attempt {}: {}{}{}",
                one.nth,
                one.attempt,
                one.kind,
                phase.unwrap_or_default(),
                voided.unwrap_or_default()
            )?;
        }
        writeln!(
            f,
            "{}: {} phases stand by the engine's own checks",
            self.seal.state,
            self.seal.mechanical.len()
        )?;
        let unnamed = self.seal.unnamed.len();
        if unnamed > 0 {
            writeln!(
                f,
                "unrecorded: {unnamed} phases passed in an older record that does not say on \
                 what, and nothing here verified them"
            )?;
        }
        let last = self.reviews.last().and_then(|one| one.decision.as_ref());
        let how = last.map(|decision| match decision.how {
            How::Attested => ", by somebody's word",
            How::Scripted => ", by a script: nobody is shown to have looked",
        });
        writeln!(
            f,
            "inspection: {}{}; independence: {}",
            self.seal.inspection,
            how.unwrap_or_default(),
            UNESTABLISHED
        )
    }
}

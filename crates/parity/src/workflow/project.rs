//! Our own engine's record, made into an exchange. Nothing of the application is changed,
//! and none of its words are taken: a reason, a note and a name are kept by their digest.

use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use rustal_wf::Broken;
use rustal_wf::Chain;
use rustal_wf::Event;
use rustal_wf::Log;
use rustal_wf::Observation;
use rustal_wf::Phase;
use rustal_wf::Program;
use rustal_wf::Review;
use rustal_wf::Reviews;

use super::Decision;
use super::Exchange;
use super::FORMAT;
use super::Inspected;
use super::Kind;
use super::OURS;
use super::Request;
use super::Seal;
use super::Seen;
use super::State;
use super::Transition;
use super::Tried;
use super::UNESTABLISHED;
use super::UNRECORDED;
use super::held;
use super::held::Told;
use super::word;
use crate::error::Error;

/// What a pass of Document holds when no document changed; the words after it are a
/// person's.
const UNWRITTEN: &str = "no document: ";

/// What it is told as.
const UNCHANGED: &str = "no-document";

/// What a transition takes from its event.
#[derive(Debug)]
struct Taken {
    /// The engine's own word.
    native: &'static str,
    /// What it is.
    kind: Kind,
    /// The commit a run begins from.
    base: Option<String>,
    /// Its phase.
    phase: Option<Phase>,
    /// Who acted; none when the record has nobody.
    actor: Option<String>,
    /// Its tree and its promise.
    revision: Option<(String, String)>,
    /// What held.
    evidence: Vec<String>,
    /// Its reason.
    because: Option<String>,
}

impl Taken {
    /// One of the kind `kind`, which the engine calls `native`.
    const fn new(native: &'static str, kind: Kind) -> Self {
        Self {
            native,
            kind,
            base: None,
            phase: None,
            actor: None,
            revision: None,
            evidence: Vec::new(),
            because: None,
        }
    }

    /// What is taken of `event`.
    fn of(event: &Event) -> Self {
        match event {
            Event::Begun { base, .. } => Self {
                base: Some(base.clone()),
                ..Self::new("begun", Kind::Begun)
            },
            Event::Passed {
                phase,
                tree,
                promise,
                proofs,
            } => Self {
                phase: Some(*phase),
                revision: Some((tree.clone(), promise.clone())),
                evidence: if proofs.is_empty() {
                    vec![UNRECORDED.to_owned()]
                } else {
                    proofs.iter().map(|proof| named(proof)).collect()
                },
                ..Self::new("passed", Kind::Passed)
            },
            Event::Held { phase, reasons } => Self {
                phase: Some(*phase),
                because: Some(reasons.join("\n")),
                ..Self::new("held", Kind::Held)
            },
            Event::Reopened { phase, because } => Self {
                phase: Some(*phase),
                because: Some(because.clone()),
                ..Self::new("reopened", Kind::Reopened)
            },
            Event::Abandoned { because } => Self {
                because: Some(because.clone()),
                ..Self::new("abandoned", Kind::Abandoned)
            },
            Event::Noted { note } => Self {
                because: Some(note.clone()),
                ..Self::new("noted", Kind::Other)
            },
            Event::Explained { says, .. } => Self {
                evidence: says.iter().map(|said| word::named(&said.page)).collect(),
                ..Self::new("explained", Kind::Other)
            },
            Event::Read { passages, .. } => Self {
                evidence: passages
                    .iter()
                    .map(|one| word::named(&one.address))
                    .collect(),
                ..Self::new("read", Kind::Other)
            },
            Event::Returned {
                sitting, passages, ..
            } => Self {
                actor: Some(word::sitting(sitting)),
                evidence: passages
                    .iter()
                    .map(|one| word::named(&one.address))
                    .collect(),
                ..Self::new("returned", Kind::Other)
            },
            Event::Decided { sitting, drafts } => Self {
                actor: sitting.as_deref().map(word::sitting),
                evidence: drafts.iter().map(|one| word::named(&one.name)).collect(),
                ..Self::new("decided", Kind::Other)
            },
            _ => Self::new("unknown", Kind::Other),
        }
    }
}

/// A proof by its name, without what a person wrote after it.
fn named(proof: &str) -> String {
    if proof.starts_with(UNWRITTEN) {
        UNCHANGED.to_owned()
    } else {
        word::named(proof)
    }
}

/// The exchange of the run `name` of the application in `app`, by the engine at the
/// commit `revision`, when it is known.
///
/// # Errors
///
/// [`Error::Results`] when a file of the run is not what our engine wrote, or two of them
/// do not agree, and [`Error::Io`] when one cannot be read.
pub fn project(app: &Path, name: &str, revision: Option<&str>) -> Result<Exchange, Error> {
    if !word::is_component(name) {
        return Err(Error::Results {
            path: app.to_path_buf(),
            fault: "a run's name is one word of letters, digits, `-` and `_`".to_owned(),
        });
    }
    let mut sources = BTreeMap::new();
    let paths = ["run", "review", "seen"].map(|kind| format!("runs/{name}.{kind}.jsonl"));
    let [record, reviews, seen] = &paths;
    let log = file(app, record, &mut sources, Log::read)?;
    let reviews = file(app, reviews, &mut sources, Reviews::read)?.unwrap_or_default();
    let seen = file(app, seen, &mut sources, Chain::<Observation>::read)?.unwrap_or_default();
    let fault = |fault: String| Error::Results {
        path: app.join(record),
        fault,
    };
    let log = log.ok_or_else(|| fault("there is no such record".to_owned()))?;
    let run = log
        .run()
        .ok_or_else(|| fault("the record is empty".to_owned()))?;
    if run.name() != name {
        return Err(fault(format!(
            "it is the record of the run `{}`",
            run.name()
        )));
    }
    let rounds = seen.events().iter().zip(seen.hashes());
    let observations: Vec<Seen> = rounds
        .map(|((_, one), line)| observation(one, line, name))
        .collect::<Result<_, String>>()
        .map_err(fault)?;
    let mut told = Told::default();
    let events = (1_usize..).zip(log.events());
    for (nth, (_, event)) in events {
        told.after(nth, event).map_err(fault)?;
    }
    let mut exchange = Exchange {
        format: FORMAT.to_owned(),
        engine: OURS.to_owned(),
        revision: revision.map_or_else(|| UNRECORDED.to_owned(), |one| format!("git:{one}")),
        run: name.to_owned(),
        base: run.base().to_owned(),
        sources,
        transitions: transitions(&log, &told),
        reviews: requests(&reviews),
        observations,
        seal: Seal {
            state: State::Open,
            last: String::new(),
            mechanical: Vec::new(),
            unnamed: Vec::new(),
            tests: UNRECORDED.to_owned(),
            inspection: Inspected::None,
            independence: UNESTABLISHED.to_owned(),
        },
        summary: String::new(),
    };
    if let Some(nth) = held::current(&exchange, &told)
        && let Some(one) = exchange.reviews.get_mut(nth.saturating_sub(1))
    {
        one.is_current = true;
    }
    exchange.seal = held::sealed(&exchange, &told);
    exchange.summary = held::summary(&exchange).map_err(fault)?;
    held::hold(&exchange).map_err(fault)?;
    Ok(exchange)
}

/// Holds `exchange` to the application in `app`: made again from its record, it is the
/// same. This is what shows where it came from.
///
/// # Errors
///
/// What [`project`] returns, and [`Error::Results`] when it is another.
pub fn again(exchange: &Exchange, app: &Path) -> Result<(), Error> {
    let revision = exchange.revision.strip_prefix("git:");
    let made = project(app, &exchange.run, revision)?;
    if made == *exchange {
        Ok(())
    } else {
        Err(Error::Results {
            path: app.to_path_buf(),
            fault: format!(
                "the run `{}` there is not the one of this exchange: made again, its summary is \
                 {}, and not {}",
                exchange.run, made.summary, exchange.summary
            ),
        })
    }
}

/// What `read` makes of the file `path` of `app`, whose digest is put in `sources`; none
/// when there is no such file.
fn file<T>(
    app: &Path,
    path: &str,
    sources: &mut BTreeMap<String, String>,
    read: impl FnOnce(&str) -> Result<T, Broken>,
) -> Result<Option<T>, Error> {
    let place = app.join(path);
    let text = match fs::read_to_string(&place) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(Error::io("read", place)(error)),
    };
    sources.insert(path.to_owned(), rustal_wf::digest(&text));
    read(&text).map(Some).map_err(|broken| Error::Results {
        path: place,
        fault: broken.to_string(),
    })
}

/// Each line of `log`, with what `told` makes of it.
fn transitions(log: &Log, told: &Told) -> Vec<Transition> {
    let lines = (1_usize..)
        .zip(log.events())
        .zip(log.hashes())
        .zip(&told.places);
    lines
        .map(|(((nth, (at, event)), line), (to, attempt))| {
            let taken = Taken::of(event);
            let because = taken.because.filter(|text| !text.trim().is_empty());
            let (tree, promise) = taken.revision.unzip();
            let voided = told.voided.iter().find(|(pass, _)| *pass == nth);
            Transition {
                nth,
                line: line.clone(),
                at: at.clone(),
                native: taken.native.to_owned(),
                kind: taken.kind,
                base: taken.base,
                phase: taken.phase,
                to: to.clone(),
                attempt: *attempt,
                actor: taken.actor.unwrap_or_else(|| UNRECORDED.to_owned()),
                tree,
                promise,
                evidence: taken.evidence,
                because: because.map(|text| rustal_wf::digest(&text)),
                voided: voided.map(|(_, by)| *by),
            }
        })
        .collect()
}

/// Each request of `reviews`, with its decision. [`Reviews`] took each decision for the
/// request before it.
fn requests(reviews: &Reviews) -> Vec<Request> {
    let mut out: Vec<Request> = Vec::new();
    let lines = reviews.events().iter().zip(reviews.hashes());
    for ((_, review), line) in lines {
        let (is_accepted, by, how, because) = match review {
            Review::Asked { request, sight } => {
                out.push(Request {
                    line: line.clone(),
                    name: request.clone(),
                    sight: sight.clone(),
                    decision: None,
                    is_current: false,
                });
                continue;
            }
            Review::Accepted {
                by, how, because, ..
            } => (true, by, how, because),
            Review::Refused {
                by, how, because, ..
            } => (false, by, how, because),
        };
        if let Some(last) = out.last_mut() {
            last.decision = Some(Decision {
                line: line.clone(),
                request: last.name.clone(),
                is_accepted,
                by: rustal_wf::digest(by),
                how: *how,
                because: rustal_wf::digest(because),
            });
        }
    }
    out
}

/// What the round of tests `one`, whose line is `line`, saw. It is asked before anything
/// is taken of it, so that nothing is lost in the taking.
///
/// # Errors
///
/// Why it is none of the run `name`'s, in words.
fn observation(one: &Observation, line: &str, name: &str) -> Result<Seen, String> {
    if one.run != name {
        return Err(format!("a round of tests is of the run `{}`", one.run));
    }
    if let Some(fault) = one.fault() {
        return Err(format!("a round of tests shows nothing: {fault}"));
    }
    let programs = one.programs.iter().map(|program| Program {
        name: word::named(&program.name),
        version: program.version.as_deref().map(word::named),
        hash: program.hash.clone(),
    });
    let tried = one.tried.iter().map(|one| Tried {
        name: word::named(&one.name),
        held: one.held,
    });
    Ok(Seen {
        line: line.to_owned(),
        attempt: one.attempt,
        tree: one.tree.clone(),
        promise: one.promise.clone(),
        programs: programs.collect(),
        tried: tried.collect(),
    })
}

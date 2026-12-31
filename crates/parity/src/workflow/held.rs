//! What must be true of an exchange, asked of its own lines.
//!
//! This shows that it agrees with itself. That it is of the record it names is another
//! thing, which [`again`](super::project::again) shows by making it from that record.

use std::collections::BTreeMap;
use std::collections::BTreeSet;

use rustal_wf::Event;
use rustal_wf::Phase;
use rustal_wf::Run;
use rustal_wf::Standing;
use serde_json::Value;

use super::Exchange;
use super::FORMAT;
use super::Inspected;
use super::Kind;
use super::Link;
use super::Request;
use super::Seal;
use super::State;
use super::Transition;
use super::UNESTABLISHED;
use super::UNRECORDED;
use super::word;
use crate::digest;

/// What a plan names when its spec asks for a review.
const ASKS: &str = "asks:review";

/// What a check begins with, as a proof.
const CHECK: &str = "check:";

/// What a scenario begins with, as a proof and as a thing that was tried.
const SCENARIO: &str = "scenario:";

/// The checks that a round of tests is, each with what the things it tries begin with.
const ROUND: [(&str, &str); 2] = [("check:scenarios", SCENARIO), ("check:audit", "audit:")];

/// What the transitions come to, by the laws of a run.
#[derive(Debug, Default)]
pub(super) struct Told {
    /// The run; none when nothing happened.
    pub(super) run: Option<Run>,
    /// The attempt it is in.
    pub(super) attempt: usize,
    /// The places of the passes that stand.
    pub(super) standing: Vec<(Phase, usize)>,
    /// Each pass that does not, with the reopening that voided it.
    pub(super) voided: Vec<(usize, usize)>,
    /// Where the run stood after each.
    pub(super) places: Vec<(String, usize)>,
}

impl Told {
    /// This after one transition more.
    ///
    /// # Errors
    ///
    /// The law it breaks, in words.
    pub(super) fn after(&mut self, nth: usize, event: &Event) -> Result<(), String> {
        let run = Run::after(self.run.take(), event)
            .map_err(|broken| format!("transition {nth}: {broken}"))?;
        match event {
            Event::Begun { .. } => {
                self.attempt = self.attempt.saturating_add(1);
                self.void(nth, Phase::Plan);
            }
            Event::Reopened { phase, .. } => {
                self.attempt = self.attempt.saturating_add(1);
                self.void(nth, *phase);
            }
            Event::Passed { phase, .. } => self.standing.push((*phase, nth)),
            _ => {}
        }
        self.places.push((place(run.standing()), self.attempt));
        self.run = Some(run);
        Ok(())
    }

    /// Voids each pass of `from` and of the phases after it, by the transition `nth`.
    fn void(&mut self, nth: usize, from: Phase) {
        let (stand, fall): (Vec<_>, Vec<_>) = self
            .standing
            .drain(..)
            .partition(|(phase, _)| *phase < from);
        self.standing = stand;
        self.voided
            .extend(fall.into_iter().map(|(_, pass)| (pass, nth)));
    }

    /// How the run ended.
    fn state(&self) -> State {
        match self.run.as_ref().map(Run::standing) {
            Some(Standing::Completed) => State::Completed,
            Some(Standing::Abandoned) => State::Abandoned,
            Some(Standing::At(_)) | None => State::Open,
        }
    }

    /// The place of the pass of `phase` that stands; none when none does.
    fn pass(&self, phase: Phase) -> Option<usize> {
        let of = self.standing.iter().find(|(one, _)| *one == phase);
        of.map(|(_, nth)| *nth)
    }
}

/// Where a run stands, as an exchange says it.
fn place(standing: Standing) -> String {
    match standing {
        Standing::At(phase) => phase.to_string(),
        Standing::Completed => State::Completed.to_string(),
        Standing::Abandoned => State::Abandoned.to_string(),
    }
}

/// `Ok` when `is_so`, and else `fault`.
fn need(is_so: bool, fault: impl FnOnce() -> String) -> Result<(), String> {
    if is_so { Ok(()) } else { Err(fault()) }
}

/// `text` when it is a digest, which is `what`.
fn digested<'text>(text: Option<&'text String>, what: &str) -> Result<&'text str, String> {
    text.map(String::as_str)
        .filter(|text| rustal_wf::is_digest(text))
        .ok_or_else(|| format!("{what} is no digest"))
}

/// Whether `one` says that its native record names nothing it stood on.
fn is_unnamed(one: &Transition) -> bool {
    matches!(one.evidence.as_slice(), [only] if only == UNRECORDED)
}

/// Holds each pass of `exchange` that names nothing to being an older record's: one that
/// kept a round of tests or a review, or promised a review, names what each pass stood on.
fn unnamed(exchange: &Exchange) -> Result<(), String> {
    let mut transitions = exchange.transitions.iter();
    let is_newer = !exchange.observations.is_empty()
        || !exchange.reviews.is_empty()
        || transitions.any(|one| one.evidence.iter().any(|name| name == ASKS));
    for one in &exchange.transitions {
        if !one.evidence.iter().any(|name| name == UNRECORDED) {
            continue;
        }
        let nth = one.nth;
        need(one.kind == Kind::Passed && is_unnamed(one), || {
            format!("transition {nth} says `{UNRECORDED}` of what it also names")
        })?;
        need(!is_newer, || {
            format!("transition {nth} does not say what it passed on, and its record would")
        })?;
    }
    Ok(())
}

/// The native event a transition stands for; one that moves no run is a note.
fn event(one: &Transition, exchange: &Exchange) -> Result<Event, String> {
    let nth = one.nth;
    let phase = || {
        one.phase
            .ok_or_else(|| format!("transition {nth} is of no phase"))
    };
    let because = || digested(one.because.as_ref(), &format!("why, of transition {nth},"));
    Ok(match one.kind {
        Kind::Begun => Event::Begun {
            run: exchange.run.clone(),
            base: one.base.clone().unwrap_or_default(),
        },
        Kind::Passed => {
            need(!one.evidence.is_empty(), || {
                format!("transition {nth} passed on nothing that is named")
            })?;
            Event::Passed {
                phase: phase()?,
                tree: digested(one.tree.as_ref(), &format!("the tree of transition {nth}"))?
                    .to_owned(),
                promise: digested(
                    one.promise.as_ref(),
                    &format!("the promise of transition {nth}"),
                )?
                .to_owned(),
                proofs: if is_unnamed(one) {
                    Vec::new()
                } else {
                    one.evidence.clone()
                },
            }
        }
        Kind::Held => Event::Held {
            phase: phase()?,
            reasons: vec![because()?.to_owned()],
        },
        Kind::Reopened => Event::Reopened {
            phase: phase()?,
            because: because()?.to_owned(),
        },
        Kind::Abandoned => Event::Abandoned {
            because: because()?.to_owned(),
        },
        Kind::Other => Event::Noted {
            note: one.native.clone(),
        },
    })
}

/// Holds `exchange` to itself: its transitions to the laws of a run, what stands beside
/// them to the lines that name it, and all of it to its summary.
pub(super) fn hold(exchange: &Exchange) -> Result<(), String> {
    need(exchange.format == FORMAT, || {
        format!("its format is `{}`, and not `{FORMAT}`", exchange.format)
    })?;
    words(exchange)?;
    let mut told = Told::default();
    let transitions = (1_usize..).zip(&exchange.transitions);
    for (nth, one) in transitions {
        need(one.nth == nth, || {
            format!("transition {nth} is missing: the next one is {}", one.nth)
        })?;
        told.after(nth, &event(one, exchange)?)?;
        need(
            told.places.last() == Some(&(one.to.clone(), one.attempt)),
            || {
                format!(
                    "transition {nth} says it leaves attempt {} at `{}`, and the ones before it \
                     do not",
                    one.attempt, one.to
                )
            },
        )?;
    }
    for one in &exchange.transitions {
        let voided = told.voided.iter().find(|(pass, _)| *pass == one.nth);
        need(one.voided == voided.map(|(_, by)| *by), || {
            format!("transition {} does not say what voided it", one.nth)
        })?;
    }
    need(
        told.run.as_ref().map(Run::base) == Some(exchange.base.as_str()),
        || "it is of another base than its last beginning".to_owned(),
    )?;
    unnamed(exchange)?;
    observations(exchange)?;
    requests(exchange, &told)?;
    links(exchange, &told)?;
    let seal = sealed(exchange, &told);
    need(exchange.seal == seal, || {
        format!(
            "its seal says that it is {}, with {} passes that stand, {} that name nothing and \
             the last line {}; its own lines come to {}, with {}, {} and {}, or to other tests or \
             another review",
            exchange.seal.state,
            exchange.seal.mechanical.len(),
            exchange.seal.unnamed.len(),
            exchange.seal.last,
            seal.state,
            seal.mechanical.len(),
            seal.unnamed.len(),
            seal.last
        )
    })?;
    need(exchange.summary == summary(exchange)?, || {
        "its summary is of other content".to_owned()
    })
}

/// The digest of all of `exchange` but its summary: of its JSON with an empty one, on one
/// line with no blank between its parts and each object's names in the order of their
/// bytes, so that a writer in any language comes to the same.
pub(super) fn summary(exchange: &Exchange) -> Result<String, String> {
    let bare = Exchange {
        summary: String::new(),
        ..exchange.clone()
    };
    let value = serde_json::to_value(&bare).map_err(|error| format!("it is no JSON: {error}"))?;
    let mut text = String::new();
    canonical(&value, &mut text);
    Ok(rustal_wf::digest(&text))
}

/// Writes `value` to `out` as [`summary`] takes it.
fn canonical(value: &Value, out: &mut String) {
    match value {
        Value::Object(fields) => {
            let fields: BTreeMap<&String, &Value> = fields.iter().collect();
            let mut mark = '{';
            for (name, value) in fields {
                out.push(mark);
                out.push_str(&Value::from(name.as_str()).to_string());
                out.push(':');
                canonical(value, out);
                mark = ',';
            }
            out.push_str(if mark == '{' { "{}" } else { "}" });
        }
        Value::Array(values) => {
            let mut mark = '[';
            for value in values {
                out.push(mark);
                canonical(value, out);
                mark = ',';
            }
            out.push_str(if mark == '[' { "[]" } else { "]" });
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {
            out.push_str(&value.to_string());
        }
    }
}

/// Holds each word of `exchange` to what may be told: names, digests and no prose.
fn words(exchange: &Exchange) -> Result<(), String> {
    let name = |text: &str, what: &str| need(word::is_name(text), || format!("{what} is no name"));
    let digest = |text: &str, what: &str| {
        need(rustal_wf::is_digest(text), || {
            format!("{what} is no digest")
        })
    };
    name(&exchange.engine, "its engine")?;
    name(&exchange.run, "its run")?;
    let revision = exchange.revision.strip_prefix("git:");
    need(
        exchange.revision == UNRECORDED || revision.is_some_and(digest::is_object),
        || "its revision is neither a whole commit nor `unrecorded`".to_owned(),
    )?;
    let nothing = rustal_wf::digest("");
    let said = |text: &str, what: &str| {
        need(text != nothing, || {
            format!("{what} is the digest of nothing")
        })?;
        digest(text, what)
    };
    need(!exchange.sources.is_empty(), || {
        "it names no file that it was made of".to_owned()
    })?;
    for (path, hash) in &exchange.sources {
        name(path, "a source")?;
        digest(hash, "a source")?;
    }
    let transitions = exchange.transitions.iter().map(|one| &one.line);
    let observations = exchange.observations.iter().map(|one| &one.line);
    let reviews = exchange.reviews.iter().flat_map(|one| {
        let decision = one.decision.as_ref().map(|decision| &decision.line);
        [Some(&one.line), decision].into_iter().flatten()
    });
    let lines = transitions.chain(observations).chain(reviews);
    let mut met = BTreeSet::new();
    for line in lines {
        digest(line, "a line")?;
        need(met.insert(line), || format!("the line {line} stands twice"))?;
    }
    for one in &exchange.transitions {
        let what = format!("a word of transition {}", one.nth);
        need(!one.at.trim().is_empty(), || format!("{what} is blank"))?;
        name(&one.native, &what)?;
        need(word::is_actor(&one.actor), || format!("{what} is no actor"))?;
        if let Some(because) = &one.because {
            said(because, &what)?;
        }
        need((one.kind == Kind::Begun) == one.base.is_some(), || {
            format!(
                "transition {} has a base, or has none, out of place",
                one.nth
            )
        })?;
        need(one.base.as_deref().is_none_or(digest::is_object), || {
            format!("the base of transition {} is no whole commit", one.nth)
        })?;
        for evidence in &one.evidence {
            name(evidence, &what)?;
        }
    }
    let decisions = exchange
        .reviews
        .iter()
        .filter_map(|one| one.decision.as_ref());
    for decision in decisions {
        said(&decision.by, "who decided")?;
        said(&decision.because, "why somebody decided")?;
    }
    for one in &exchange.observations {
        for program in &one.programs {
            name(&program.name, "a program")?;
            need(program.version.as_deref().is_none_or(word::is_name), || {
                format!("the version of `{}` is no name", program.name)
            })?;
            need(
                program.hash.as_deref().is_none_or(rustal_wf::is_digest),
                || format!("the hash of `{}` is no digest", program.name),
            )?;
        }
    }
    Ok(())
}

/// The pass of `phase` that stood in the attempt `attempt`: its own, or an earlier one's
/// that no reopening had voided by then.
fn pass(exchange: &Exchange, phase: Phase, attempt: usize) -> Option<&Transition> {
    let is_voided = |by: usize| {
        let by = by
            .checked_sub(1)
            .and_then(|nth| exchange.transitions.get(nth));
        by.is_none_or(|by| by.attempt <= attempt)
    };
    exchange.transitions.iter().rev().find(|one| {
        one.kind == Kind::Passed
            && one.phase == Some(phase)
            && one.attempt <= attempt
            && !one.voided.is_some_and(is_voided)
    })
}

/// The commit that the attempt `attempt` is on.
fn base(exchange: &Exchange, attempt: usize) -> Option<&String> {
    let begun = exchange.transitions.iter().rev();
    let mut begun = begun.filter(|one| one.kind == Kind::Begun && one.attempt <= attempt);
    begun.next()?.base.as_ref()
}

/// Holds each round of tests to the pass of code that it ran on.
fn observations(exchange: &Exchange) -> Result<(), String> {
    let attempts = exchange.transitions.last().map_or(0, |one| one.attempt);
    let mut before = 0;
    for one in &exchange.observations {
        let attempt = one.attempt;
        need((1..=attempts).contains(&attempt), || {
            format!("a round of tests is of attempt {attempt}, and the run has {attempts}")
        })?;
        need(before <= attempt, || {
            format!("a round of tests of attempt {attempt} stands after one of {before}")
        })?;
        before = attempt;
        let code = pass(exchange, Phase::Code, attempt).ok_or_else(|| {
            format!("a round of tests is of attempt {attempt}, whose code did not pass")
        })?;
        need(
            code.tree.as_ref() == Some(&one.tree) && code.promise.as_ref() == Some(&one.promise),
            || {
                format!(
                    "the tests of attempt {attempt} ran on another revision than its code passed on"
                )
            },
        )?;
        need(!one.programs.is_empty(), || {
            format!("the tests of attempt {attempt} name no program")
        })?;
        need(!one.tried.is_empty(), || {
            format!("the tests of attempt {attempt} tried nothing that is named")
        })?;
        let mut met = BTreeSet::new();
        for tried in &one.tried {
            need(
                word::is_name(&tried.name) && met.insert(&tried.name),
                || format!("the tests of attempt {attempt} name one thing twice, or none"),
            )?;
        }
    }
    Ok(())
}

/// Holds each request to its place, to the run and to the revision of its attempt, and its
/// decision to it.
fn requests(exchange: &Exchange, told: &Told) -> Result<(), String> {
    let current = current(exchange, told);
    let requests = (1_usize..).zip(&exchange.reviews);
    for (nth, one) in requests {
        let sight = &one.sight;
        need(one.name == rustal_wf::requested(nth, sight), || {
            format!("the request {nth} is not named for its place and for what it is of")
        })?;
        need(
            rustal_wf::is_digest(&one.line) && rustal_wf::is_digest(&sight.pages),
            || format!("the request {nth} has no line or no pages"),
        )?;
        // One way to write a number: `01` and `+1` are none.
        let attempt: Option<usize> = sight.attempt.parse().ok();
        let attempt = attempt.filter(|attempt| attempt.to_string() == sight.attempt);
        let document = attempt.and_then(|attempt| {
            pass(exchange, Phase::Document, attempt).filter(|one| one.attempt == attempt)
        });
        let is_of = document.is_some_and(|document| {
            document.tree.as_ref() == Some(&sight.tree)
                && document.promise.as_ref() == Some(&sight.promise)
                && base(exchange, document.attempt) == Some(&sight.base)
        });
        need(sight.run == exchange.run && is_of, || {
            format!(
                "the request {nth} is of no attempt of this run whose documents passed on that \
                 revision and base"
            )
        })?;
        need(one.is_current == (current == Some(nth)), || {
            format!("the request {nth} is not as current as it says")
        })?;
        if let Some(decision) = &one.decision {
            let is_whole = [&decision.by, &decision.because, &decision.line]
                .into_iter()
                .all(|text| rustal_wf::is_digest(text));
            need(decision.request == one.name && is_whole, || {
                format!("the decision of the request {nth} is of another, or lacks a part")
            })?;
        } else {
            // One that nobody decided was left by a reopening or by a later request.
            need(!one.is_current || told.state() != State::Completed, || {
                "the run is completed, and its last request was not decided".to_owned()
            })?;
        }
    }
    Ok(())
}

/// Holds what the passes of Test and Complete name to what stands beside the record, and
/// that to them.
fn links(exchange: &Exchange, told: &Told) -> Result<(), String> {
    for one in &exchange.transitions {
        let is_pass = one.kind == Kind::Passed;
        let seen = Link::Seen.of(&one.evidence);
        let is_test = is_pass && one.phase == Some(Phase::Test);
        need(is_test || seen.is_empty(), || {
            format!("transition {} is no pass of test, and names one", one.nth)
        })?;
        if is_test {
            tested(exchange, one, &seen)?;
        }
        let review = Link::Review.of(&one.evidence);
        let is_end = is_pass && one.phase == Some(Phase::Complete);
        need(is_end || review.is_empty(), || {
            format!(
                "transition {} completes nothing, and names a review",
                one.nth
            )
        })?;
        if is_end {
            reviewed(exchange, one, &review)?;
        }
    }
    need(told.run.is_some(), || "nothing happened in it".to_owned())?;
    if exchange.engine == super::OURS {
        native(exchange)?;
    }
    Ok(())
}

/// Holds `test`, a pass of Test that names the lines `named`, to the last round of its
/// attempt, and each thing it says held to where that was seen. An earlier round may have
/// failed. One with no round beside it is from before they were kept, and its seal says
/// so.
fn tested(exchange: &Exchange, test: &Transition, named: &[String]) -> Result<(), String> {
    let mut rounds = exchange.observations.iter().rev();
    let last = rounds.find(|seen| seen.attempt == test.attempt);
    let is_so = match (last, named) {
        (None, []) => true,
        (Some(last), [line]) => last.line == *line && last.tried.iter().all(|one| one.held),
        _ => false,
    };
    need(is_so, || {
        format!(
            "transition {} does not stand on the last tests of attempt {}, all of them held",
            test.nth, test.attempt
        )
    })?;
    if is_unnamed(test) {
        return Ok(());
    }
    let code = pass(exchange, Phase::Code, test.attempt);
    for proof in &test.evidence {
        // A check of the round is all it tried of its kind; any other is one of code's.
        let is_seen = if let Some(kind) = ROUND.iter().find(|(check, _)| check == proof) {
            last.is_none_or(|last| last.tried.iter().any(|one| one.name.starts_with(kind.1)))
        } else if proof.starts_with(CHECK) {
            code.is_some_and(|code| code.evidence.contains(proof))
        } else if proof.starts_with(SCENARIO) {
            last.is_none_or(|last| last.tried.iter().any(|one| one.name == *proof))
        } else {
            proof.starts_with(Link::Seen.kind())
        };
        need(is_seen, || {
            format!(
                "transition {} says that `{proof}` held, and nothing of its attempt shows it",
                test.nth
            )
        })?;
    }
    Ok(())
}

/// Holds `end`, a pass of Complete that names the lines `named`, to the acceptance of its
/// attempt, when one was asked for or its plan promised one.
fn reviewed(exchange: &Exchange, end: &Transition, named: &[String]) -> Result<(), String> {
    let attempt = end.attempt.to_string();
    let mut asked = exchange.reviews.iter().rev();
    let last = asked.find(|one| one.sight.attempt == attempt);
    let plan = pass(exchange, Phase::Plan, end.attempt);
    let is_promised = plan.is_some_and(|plan| plan.evidence.iter().any(|one| one == ASKS));
    let is_so = match (last, named) {
        (None, []) => !is_promised,
        (Some(last), [line]) => last
            .decision
            .as_ref()
            .is_some_and(|decision| decision.is_accepted && decision.line == *line),
        _ => false,
    };
    need(is_so, || {
        format!(
            "transition {} does not stand on an acceptance of attempt {attempt}, and it needed one",
            end.nth
        )
    })
}

/// Holds an exchange of our own engine to the files it keeps a run in. Another engine
/// names its own.
fn native(exchange: &Exchange) -> Result<(), String> {
    for (kind, is_there) in [
        ("run", true),
        ("seen", !exchange.observations.is_empty()),
        ("review", !exchange.reviews.is_empty()),
    ] {
        let path = format!("runs/{}.{kind}.jsonl", exchange.run);
        need(exchange.sources.contains_key(&path) == is_there, || {
            format!("{path} is named and tells nothing, or tells something and is not named")
        })?;
    }
    Ok(())
}

/// The place, from 1, of the request that is of the run as `told` leaves it.
pub(super) fn current(exchange: &Exchange, told: &Told) -> Option<usize> {
    let run = told.run.as_ref()?;
    let Request { sight, .. } = exchange.reviews.last()?;
    let is_current = sight.run == exchange.run
        && sight.base == exchange.base
        && sight.attempt == told.attempt.to_string()
        && Some(sight.tree.as_str()) == run.tree()
        && Some(sight.promise.as_str()) == run.promise();
    is_current.then_some(exchange.reviews.len())
}

/// The seal the lines of `exchange` come to.
pub(super) fn sealed(exchange: &Exchange, told: &Told) -> Seal {
    let inspection = match exchange.reviews.last() {
        None => Inspected::None,
        Some(_) if current(exchange, told).is_none() => Inspected::Stale,
        Some(one) => match &one.decision {
            None => Inspected::Waiting,
            Some(decision) if decision.is_accepted => Inspected::Accepted,
            Some(_) => Inspected::Refused,
        },
    };
    let last = exchange.transitions.last();
    let tested = told.pass(Phase::Test).and_then(|nth| {
        let test = exchange.transitions.get(nth.checked_sub(1)?)?;
        Link::Seen.of(&test.evidence).pop()
    });
    let is_bare = |nth: &usize| {
        let one = nth
            .checked_sub(1)
            .and_then(|nth| exchange.transitions.get(nth));
        one.is_some_and(is_unnamed)
    };
    let standing = told.standing.iter().map(|(_, nth)| *nth);
    let (unnamed, mechanical) = standing.partition(is_bare);
    Seal {
        state: told.state(),
        last: last.map(|one| one.line.clone()).unwrap_or_default(),
        mechanical,
        unnamed,
        tests: tested.unwrap_or_else(|| UNRECORDED.to_owned()),
        inspection,
        independence: UNESTABLISHED.to_owned(),
    }
}

//! One run of an engine's cases, as a folder keeps it: `RESULTS.md` is its contract.
//!
//! `run.jsonl` gets a line when something is known, and each other file is named there by
//! its hash. So a run that was cut short is read as that, and no case of it that did not
//! end is a failure. [`Results::read`] refuses a folder that does not agree with itself.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::iter;
use std::path::Component;
use std::path::Path;

use jiff::Timestamp;
use serde::Deserialize;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::error::Error;
use crate::plain;
use crate::plain::Kept;

/// What a run says it is.
pub const FORMAT: &str = "ignibyte.results/1";

/// The file whose lines are the run.
pub const RUN: &str = "run.jsonl";

/// The largest file of a run that is read, in bytes.
const LARGEST: u64 = 64 << 20;

/// A line of a run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "what", rename_all = "kebab-case")]
pub enum Line {
    /// What the run stands on. It is the first.
    Run(Box<Run>),
    /// A round began.
    Round(Edge),
    /// A case began.
    Begun(Begun),
    /// A step of the case began.
    Step(Step),
    /// The case ended.
    Case(Named),
    /// The round ended.
    Closed(Closed),
    /// Something of the harness went wrong. It is no case's verdict.
    Fault(Fault),
    /// Every case ended. It is the last.
    End(End),
}

/// What a run stands on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Run {
    /// What it is, `ignibyte.results/1`.
    pub format: String,
    /// The engine, as its manifest names it.
    pub engine: String,
    /// What its cases ran against.
    pub scope: Scope,
    /// The digest of the manifest its cases are of.
    pub manifest: String,
    /// The commit that was run, after `git:`.
    pub revision: String,
    /// Which attempt it is, from 1.
    pub attempt: u32,
    /// The digest of the run before it, of a second attempt.
    pub after: Option<String>,
    /// The host's time.
    pub at: Timestamp,
    /// What was planted, when it is a control and no result.
    pub control: Option<Control>,
    /// What another engine's run must have the same, by name.
    pub conditions: BTreeMap<String, String>,
    /// What is this engine's own, by name.
    pub own: BTreeMap<String, String>,
    /// Each input the manifest says is absent, with what settles it here.
    pub settles: BTreeMap<String, String>,
    /// The kinds of effect it records.
    pub records: Vec<String>,
    /// What it does not keep, each with why.
    pub aside: BTreeMap<String, String>,
    /// Its rounds and their cases, in order.
    pub order: Vec<Round>,
}

/// What the cases of a run ran against.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    /// The engine's application.
    Application,
    /// Something made up for a test of the runner.
    Fixture,
}

/// What a control was made to do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Control {
    /// The case that must pass as it is.
    pub sound: String,
    /// The case that must fail.
    pub planted: String,
    /// What was in its file.
    pub was: String,
    /// What is there now.
    pub is: String,
    /// The words of the new text its failure must tell, which the old one has not.
    pub told: String,
    /// The case in which the runner was stopped.
    pub stopped: String,
}

/// A round: cases on one start, one after another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Round {
    /// Its name.
    pub name: String,
    /// Its cases, by the names of their files.
    pub cases: Vec<String>,
}

/// The state a round began or ended with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edge {
    /// The round.
    pub round: String,
    /// The state.
    pub file: File,
}

/// How a round ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Closed {
    /// The round.
    pub round: String,
    /// The state it left.
    pub file: File,
    /// What the runner itself reported of its cases: a list of [`Reported`].
    pub runner: File,
}

/// A case in the runner's own report, of which nothing else is kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reported {
    /// The case.
    pub case: String,
    /// The runner's word for how it ended.
    pub status: String,
    /// Which try it is, from 0.
    pub retry: u32,
    /// When it began, by the runner's clock.
    pub began: Timestamp,
    /// How long it took, in milliseconds.
    pub ms: u64,
}

/// A file of the run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct File {
    /// Its path in the run's folder.
    pub path: String,
    /// Its digest, after `sha256:`.
    pub digest: String,
}

/// A case that began.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Begun {
    /// The case.
    pub case: String,
    /// Its file and each one it imports, by its digest.
    pub files: BTreeMap<String, String>,
}

/// A step that began.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    /// The case.
    pub case: String,
    /// Its words in the model.
    pub name: String,
}

/// A case that ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Named {
    /// The case.
    pub case: String,
    /// What was seen of it.
    pub file: File,
}

/// A fault of the harness.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fault {
    /// What went wrong.
    pub said: String,
}

/// The end of a run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct End {
    /// The host's time.
    pub at: Timestamp,
    /// How many cases ended.
    pub cases: usize,
}

/// What was seen of a case that ended.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Seen {
    /// The case.
    pub case: String,
    /// The app's time when the case before it was over, and when this one was.
    pub within: [Timestamp; 2],
    /// Whether it held.
    pub verdict: Verdict,
    /// The runner's own word for that.
    pub status: String,
    /// How long it took, in milliseconds.
    pub ms: u64,
    /// What the model expects of it.
    pub expected: Expected,
    /// Its steps, its start the first and its outcome the last.
    pub steps: Vec<Done>,
    /// What it asserted, in order.
    pub assertions: Vec<Assertion>,
    /// What went wrong, in the runner's words.
    pub errors: Vec<String>,
    /// What the case noted of itself.
    pub notes: Vec<String>,
    /// The app's commands it ran.
    pub commands: Vec<Ran>,
    /// What it changed.
    pub effects: Effects,
    /// What a failure left.
    pub artifacts: Vec<File>,
    /// What of it could not be read or kept, so that nobody can compare it.
    pub unread: Vec<String>,
}

/// A case as the product's model tells it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Expected {
    /// What it starts from.
    pub starts: String,
    /// What is done.
    pub steps: Vec<String>,
    /// What comes of it.
    pub outcome: String,
}

/// Whether a case that ended held.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    /// It did.
    Pass,
    /// It did not.
    Fail,
}

/// A step that ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Done {
    /// Its words in the model.
    pub name: String,
    /// Whether it held.
    pub held: bool,
    /// How long it took, in milliseconds.
    pub ms: u64,
}

/// An assertion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assertion {
    /// The step it is in, or none.
    pub step: Option<String>,
    /// What it asserts, in the runner's words.
    pub said: String,
    /// Whether it held.
    pub held: bool,
}

/// A command of the app's that a step ran.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ran {
    /// Its words, without the program's own name.
    pub words: Vec<Kept>,
    /// How many bytes it was given on its standard input.
    pub input: usize,
    /// How it ended, or none when a signal ended it.
    pub exit: Option<i32>,
    /// How long it took, in milliseconds.
    pub ms: u64,
    /// What it said, line by line.
    pub said: Vec<Kept>,
    /// The warnings and errors it logged, each by its digest after its level.
    pub logged: Vec<Kept>,
    /// The mails it sent, in order.
    pub mails: Vec<Mail>,
}

/// A mail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mail {
    /// To whom it is.
    pub to: Kept,
    /// Who has a copy.
    pub cc: Kept,
    /// Who has one the others do not see.
    pub bcc: Kept,
    /// Its subject.
    pub subject: Kept,
    /// How many files are with it.
    pub attachments: usize,
    /// Its text.
    pub text: Kept,
}

/// A row, by its columns.
pub type Row = BTreeMap<String, Option<Kept>>;

/// What a case changed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Effects {
    /// The rows, by table.
    pub tables: BTreeMap<String, Rows>,
    /// How many rows a table has whose content is not kept, before and after.
    pub counts: BTreeMap<String, [usize; 2]>,
    /// The last number of each sequence that moved, before and after.
    pub sequences: BTreeMap<String, [Option<i64>; 2]>,
    /// The stored files, by disk and path.
    pub files: BTreeMap<String, [Option<Bytes>; 2]>,
}

/// The rows of a table that changed, by their ids.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rows {
    /// The new ones.
    pub added: BTreeMap<String, Row>,
    /// The ones that are gone, as they were.
    pub removed: BTreeMap<String, Row>,
    /// Of the others, each column that changed, before and after.
    pub changed: BTreeMap<String, BTreeMap<String, [Option<Kept>; 2]>>,
}

/// The bytes of a stored file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bytes {
    /// How many.
    pub size: usize,
    /// Their digest, after `sha256:`.
    pub digest: String,
}

/// How far a case came.
#[derive(Debug, Clone, PartialEq)]
pub enum State {
    /// It ended.
    Ended(Box<Seen>),
    /// The run was cut short in it: in the step named, if one had begun.
    Cut(Option<String>),
    /// The run was cut short before it.
    Unreached,
}

/// A run that was read, sound in itself.
#[derive(Debug)]
pub struct Results {
    /// What it stands on.
    pub run: Run,
    /// The digest of `run.jsonl`, by which another names it.
    pub digest: String,
    /// Each case, by name.
    pub cases: BTreeMap<String, State>,
    /// The files each case that began was given.
    pub given: BTreeMap<String, BTreeMap<String, String>>,
    /// The digest of the state each round began with.
    pub starts: BTreeMap<String, String>,
    /// What went wrong of the harness.
    pub faults: Vec<String>,
    /// Whether it came to its end.
    pub is_whole: bool,
}

impl Seen {
    /// Holds its verdict to its status, its steps, its assertions and its errors.
    fn is_told(&self) -> Result<(), String> {
        // One that is asked again until it holds did not hold before: the last is what counts.
        let mut last: BTreeMap<(Option<&str>, &str), bool> = BTreeMap::new();
        for one in &self.assertions {
            last.insert((one.step.as_deref(), &one.said), one.held);
        }
        let is_held = self.steps.iter().all(|step| step.held) && last.values().all(|held| *held);
        let Expected {
            starts,
            steps,
            outcome,
        } = &self.expected;
        let mut told = iter::once(starts).chain(steps).chain([outcome]);
        // A case that failed has the first of them, and no other.
        let is_known = self
            .steps
            .iter()
            .all(|step| told.next() == Some(&step.name));
        if !is_known {
            return Err("its steps are not the model's".to_owned());
        }
        let is_done = told.next().is_none();
        match (self.verdict, self.status.as_str()) {
            (Verdict::Pass, "passed") if is_held && is_done && self.errors.is_empty() => Ok(()),
            (Verdict::Pass, "passed") => {
                Err("it passed, and a step, an assertion or an error says no".to_owned())
            }
            (Verdict::Fail, "failed" | "timedOut") if self.errors.is_empty() => {
                Err("it failed, and says nothing of why".to_owned())
            }
            (Verdict::Fail, "failed" | "timedOut") => Ok(()),
            (verdict, status) => Err(format!("its verdict is {verdict}, and its status {status}")),
        }
    }
}

impl Effects {
    /// Whether nothing was changed.
    #[must_use]
    pub fn is_none(&self) -> bool {
        *self == Self::default()
    }
}

impl Results {
    /// The run in `folder`.
    ///
    /// # Errors
    ///
    /// [`Error::Results`] when it is none, or does not agree with itself: a file that is not
    /// there or has other bytes, a case that is not of its order, or one that ended twice.
    pub fn read(folder: &Path) -> Result<Self, Error> {
        let refused = |fault: String| Error::Results {
            path: folder.to_path_buf(),
            fault,
        };
        let text = text(folder, RUN).map_err(refused)?;
        // A kill may leave the start of a line, which says nothing yet.
        let whole = text.rfind('\n').map_or(0, |at| at + 1);
        let lines = text.get(..whole).unwrap_or_default();
        let mut reading = Reading::new(lines).map_err(refused)?;
        for (at, line) in lines.lines().enumerate().skip(1) {
            let line: Line = serde_json::from_str(line)
                .map_err(|error| refused(format!("line {}: {error}", at + 1)))?;
            reading
                .take(folder, line)
                .map_err(|fault| refused(format!("line {}: {fault}", at + 1)))?;
        }
        if reading.results.is_whole && whole < text.len() {
            return Err(refused("something is after its end".to_owned()));
        }
        reading.results.digest = plain::declared(text.as_bytes());
        Ok(reading.results)
    }

    /// Whether each case of it ended and passed, and it is no control.
    #[must_use]
    pub fn is_passed(&self) -> bool {
        let is_passed =
            |state: &State| matches!(state, State::Ended(seen) if seen.verdict == Verdict::Pass);
        self.run.control.is_none() && self.is_whole && self.cases.values().all(is_passed)
    }

    /// What a control did not show, or nothing when it shows that this engine's runner can
    /// tell a failure, and one it did not finish.
    ///
    /// # Errors
    ///
    /// What is missing.
    pub fn control(&self) -> Result<&Control, String> {
        let control = self.run.control.as_ref().ok_or("it is no control")?;
        if let Some(fault) = self.faults.first() {
            return Err(format!("its harness went wrong: {fault}"));
        }
        let Control { was, is, told, .. } = control;
        let is_planted =
            !was.is_empty() && !told.trim().is_empty() && is.contains(told) && !was.contains(told);
        if !is_planted {
            return Err("nothing was planted that a failure could tell".to_owned());
        }
        let verdict = |case: &str| match self.cases.get(case) {
            Some(State::Ended(seen)) => Some(seen.verdict),
            _ => None,
        };
        if verdict(&control.sound) != Some(Verdict::Pass) {
            return Err(format!("{} did not pass as it is", control.sound));
        }
        let Some(State::Ended(planted)) = self.cases.get(&control.planted) else {
            return Err(format!("{} did not end", control.planted));
        };
        // The planted words must be what it failed by, and not something else.
        let is_told = planted.errors.iter().any(|error| error.contains(told));
        if planted.verdict != Verdict::Fail || !is_told {
            return Err(format!(
                "{} did not fail by what was planted",
                control.planted
            ));
        }
        if !matches!(self.cases.get(&control.stopped), Some(State::Cut(Some(_)))) {
            return Err(format!("{} was not cut short in a step", control.stopped));
        }
        if self.is_whole || !self.cases.values().any(|state| *state == State::Unreached) {
            return Err("every case of it was reached".to_owned());
        }
        Ok(control)
    }
}

/// A run while its lines are read.
struct Reading {
    /// The run so far.
    results: Results,
    /// The case that began and did not end, with its steps in order.
    open: Option<(String, Vec<String>)>,
    /// The cases that did not begin yet, the next one last, each with its round.
    left: Vec<(String, String)>,
    /// The round that is open.
    round: Option<String>,
    /// How many rounds are closed.
    closed: usize,
    /// How many cases ended.
    ended: usize,
}

impl Reading {
    /// Reads the first of `lines`.
    fn new(lines: &str) -> Result<Self, String> {
        let first = lines.lines().next().ok_or("it has no line")?;
        let line: Line = serde_json::from_str(first).map_err(|error| format!("line 1: {error}"))?;
        let Line::Run(run) = line else {
            return Err("its first line is not what it stands on".to_owned());
        };
        let run = *run;
        if run.format != FORMAT {
            return Err(format!("its format is `{}`, not `{FORMAT}`", run.format));
        }
        if run.attempt == 0 || (run.attempt > 1) != run.after.is_some() {
            return Err("a second attempt names the run before it, and no first does".to_owned());
        }
        let digests = run.after.iter().chain([&run.manifest]);
        if !digests.into_iter().all(|one| plain::is_declared(one)) {
            return Err("a digest is not written as one".to_owned());
        }
        let mut cases = BTreeMap::new();
        let mut left = Vec::new();
        let mut rounds = BTreeSet::new();
        for round in &run.order {
            if !rounds.insert(&round.name) {
                return Err(format!("its order has the round {} twice", round.name));
            }
            for case in &round.cases {
                if cases.insert(case.clone(), State::Unreached).is_some() {
                    return Err(format!("its order has {case} twice"));
                }
                left.push((round.name.clone(), case.clone()));
            }
        }
        if cases.is_empty() {
            return Err("it has no case".to_owned());
        }
        left.reverse();
        Ok(Self {
            results: Results {
                run,
                digest: String::new(),
                cases,
                given: BTreeMap::new(),
                starts: BTreeMap::new(),
                faults: Vec::new(),
                is_whole: false,
            },
            open: None,
            left,
            round: None,
            closed: 0,
            ended: 0,
        })
    }

    /// Takes the next line.
    fn take(&mut self, folder: &Path, line: Line) -> Result<(), String> {
        if self.results.is_whole {
            return Err("something is after its end".to_owned());
        }
        match line {
            Line::Run(_) => Err("it says twice what it stands on".to_owned()),
            Line::Round(edge) => {
                let next = self.results.run.order.get(self.closed);
                if self.round.is_some() || next.is_none_or(|next| next.name != edge.round) {
                    return Err(format!("the round {} is not the next", edge.round));
                }
                text(folder, &edge.file.path).and_then(|text| held(&text, &edge.file))?;
                let start = (edge.round.clone(), edge.file.digest);
                self.results.starts.extend([start]);
                self.round = Some(edge.round);
                Ok(())
            }
            Line::Begun(begun) => {
                let next = self.left.pop();
                let is_next = next.is_some_and(|(round, case)| {
                    case == begun.case && self.round.as_ref() == Some(&round)
                });
                if self.open.is_some() || !is_next {
                    return Err(format!("{} is not the next case", begun.case));
                }
                if !begun.files.contains_key(&begun.case) {
                    return Err(format!("{} does not name its own file", begun.case));
                }
                self.results
                    .cases
                    .insert(begun.case.clone(), State::Cut(None));
                self.results.given.insert(begun.case.clone(), begun.files);
                self.open = Some((begun.case, Vec::new()));
                Ok(())
            }
            Line::Step(step) => match &mut self.open {
                Some((case, steps)) if *case == step.case => {
                    steps.push(step.name.clone());
                    let state = State::Cut(Some(step.name));
                    self.results.cases.insert(step.case, state);
                    Ok(())
                }
                _ => Err(format!("a step is of {}, which is not open", step.case)),
            },
            Line::Case(named) => self.case(folder, &named),
            Line::Closed(closed) => self.closed(folder, &closed),
            Line::Fault(fault) => {
                self.results.faults.push(fault.said);
                Ok(())
            }
            Line::End(end) => {
                let is_over = self.closed == self.results.run.order.len();
                if !is_over || end.cases != self.ended || end.cases != self.results.cases.len() {
                    return Err("it says it ended, and not every case did".to_owned());
                }
                if !self.results.faults.is_empty() {
                    return Err("it says it ended, after a fault of the harness".to_owned());
                }
                self.results.is_whole = true;
                Ok(())
            }
        }
    }

    /// Takes the end of a round.
    fn closed(&mut self, folder: &Path, closed: &Closed) -> Result<(), String> {
        let name = &closed.round;
        let is_left = self.left.iter().any(|(round, _)| round == name);
        if self.round.as_ref() != Some(name) || self.open.is_some() || is_left {
            return Err(format!("the round {name} is not over"));
        }
        text(folder, &closed.file.path).and_then(|text| held(&text, &closed.file))?;
        let runner = text(folder, &closed.runner.path)?;
        held(&runner, &closed.runner)?;
        let reported: Vec<Reported> = json(&closed.runner.path, &runner)?;
        let order = self.results.run.order.get(self.closed);
        let cases = order.map_or(&[][..], |round| &round.cases);
        let says = |reported: &Reported, case: &String| {
            let status = match self.results.cases.get(case) {
                Some(State::Ended(seen)) => Some(&seen.status),
                _ => None,
            };
            reported.case == *case && reported.retry == 0 && Some(&reported.status) == status
        };
        let is_same = reported.len() == cases.len()
            && reported
                .iter()
                .zip(cases)
                .all(|(one, case)| says(one, case))
            && reported.is_sorted_by_key(|one| one.began);
        if !is_same {
            return Err(format!("the runner's own report of {name} says otherwise"));
        }
        self.round = None;
        self.closed += 1;
        Ok(())
    }

    /// Takes a case that ended.
    fn case(&mut self, folder: &Path, named: &Named) -> Result<(), String> {
        let begun = match self.open.take() {
            Some((case, steps)) if case == named.case => steps,
            _ => return Err(format!("{} ended, and was not open", named.case)),
        };
        let seen = text(folder, &named.file.path)?;
        held(&seen, &named.file)?;
        let seen: Seen = json(&named.file.path, &seen)?;
        if seen.case != named.case {
            return Err(format!("{} is of {}", named.file.path, seen.case));
        }
        if seen.within[0] > seen.within[1] {
            return Err(format!("{} ended before it began", seen.case));
        }
        if !seen.steps.iter().map(|step| &step.name).eq(&begun) {
            return Err(format!("{} has other steps than began", seen.case));
        }
        seen.is_told()
            .map_err(|fault| format!("{}: {fault}", seen.case))?;
        for artifact in &seen.artifacts {
            let bytes = bytes(folder, &artifact.path)?;
            if plain::declared(&bytes) != artifact.digest {
                return Err(format!("{} has other bytes", artifact.path));
            }
        }
        self.ended += 1;
        self.results
            .cases
            .insert(named.case.clone(), State::Ended(Box::new(seen)));
        Ok(())
    }
}

/// Holds `text` to the digest `file` gives it.
fn held(text: &str, file: &File) -> Result<(), String> {
    if plain::declared(text.as_bytes()) == file.digest {
        Ok(())
    } else {
        Err(format!("{} has other bytes", file.path))
    }
}

/// The JSON `text` of the file `name`.
fn json<T: DeserializeOwned>(name: &str, text: &str) -> Result<T, String> {
    serde_json::from_str(text).map_err(|error| format!("{name}: {error}"))
}

/// The text of the file `name` of the run in `folder`.
fn text(folder: &Path, name: &str) -> Result<String, String> {
    String::from_utf8(bytes(folder, name)?).map_err(|_| format!("{name} is no text"))
}

/// The bytes of the file `name` of the run in `folder`, which is no link and in no other.
fn bytes(folder: &Path, name: &str) -> Result<Vec<u8>, String> {
    let unread = |_| format!("{name} is not there");
    let mut at = folder.to_path_buf();
    for part in Path::new(name).components() {
        let Component::Normal(part) = part else {
            return Err(format!("{name} leads out of the run"));
        };
        at.push(part);
        if at.symlink_metadata().map_err(unread)?.is_symlink() {
            return Err(format!("{name} is behind a link"));
        }
    }
    let about = at.metadata().map_err(unread)?;
    if !about.is_file() || about.len() > LARGEST {
        return Err(format!("{name} is no file, or too large"));
    }
    fs::read(&at).map_err(unread)
}

impl fmt::Display for Verdict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Pass => "pass",
            Self::Fail => "fail",
        })
    }
}

impl fmt::Display for State {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ended(seen) => write!(f, "{}", seen.verdict),
            Self::Cut(Some(step)) => write!(f, "not-run: cut short in `{step}`"),
            Self::Cut(None) => f.write_str("not-run: cut short before its first step"),
            Self::Unreached => f.write_str("not-run: never begun"),
        }
    }
}

impl fmt::Display for Results {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Run {
            engine,
            revision,
            attempt,
            ..
        } = &self.run;
        let kind = if self.run.control.is_some() {
            "a control"
        } else {
            "a run"
        };
        writeln!(f, "{engine}: {kind} of {revision}, attempt {attempt}")?;
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for round in &self.run.order {
            for case in &round.cases {
                let Some(state) = self.cases.get(case) else {
                    continue;
                };
                writeln!(f, "{} {case}: {state}", round.name)?;
                let word = match state {
                    State::Ended(seen) if seen.verdict == Verdict::Pass => "pass",
                    State::Ended(_) => "fail",
                    State::Cut(_) | State::Unreached => "not-run",
                };
                *counts.entry(word).or_default() += 1;
                if let State::Ended(seen) = state {
                    for error in seen.errors.iter().filter_map(|one| one.lines().next()) {
                        writeln!(f, "    {error}")?;
                    }
                    for what in &seen.unread {
                        writeln!(f, "    not kept: {what}")?;
                    }
                }
            }
        }
        for fault in &self.faults {
            writeln!(f, "the harness: {fault}")?;
        }
        let counts: Vec<String> = counts
            .iter()
            .map(|(word, count)| format!("{count} {word}"))
            .collect();
        let end = if self.is_whole { "whole" } else { "cut short" };
        writeln!(
            f,
            "{} cases: {}; {end}",
            self.cases.len(),
            counts.join(", ")
        )
    }
}

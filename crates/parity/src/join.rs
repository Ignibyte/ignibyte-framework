//! Two engines' runs of the same cases, held to each other case by case.
//!
//! A case is [`Word::Matched`] only when both sides count, both passed, and everything that
//! was recorded of it is the same by the rules of `pairs`. That is no pass: a reviewer gives
//! one. What a side lacks, or what cannot be compared, makes the case
//! [`Word::Unverified`], with every reason; nothing is matched by being left out.

mod pairs;

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fmt;
use std::path::PathBuf;

use serde::Serialize;

use crate::error::Error;
use crate::join::pairs::Pairs;
use crate::manifest::Case;
use crate::manifest::Manifest;
use crate::manifest::Read;
use crate::results::Results;
use crate::results::Round;
use crate::results::Run;
use crate::results::Scope;
use crate::results::Seen;
use crate::results::State;
use crate::results::Verdict;
use crate::trial::effects;

/// What a report says it is.
const FORMAT: &str = "ignibyte.join/1";

/// What a run must say it ran under. One that is left out on both sides is no agreement.
const CONDITIONS: [&str; 14] = [
    "browser",
    "clock of a command",
    "clock of node",
    "clock of the app",
    "clock of the browser",
    "clock of the database",
    "database",
    "drivers",
    "fixture",
    "fixture inputs",
    "limits",
    "locale of the database",
    "node",
    "runner",
];

/// What a run must say of its own engine, by any one of the names beside each other.
const OWN: [&[&str]; 5] = [
    &["program"],
    &["tool"],
    &["compiler", "rustc"],
    &["host"],
    &["environment"],
];

/// One side, as it is offered: a manifest, and a run of it if there is one.
#[derive(Debug)]
pub struct Offer {
    /// The engine's manifest.
    pub manifest: PathBuf,
    /// The folder of its run.
    pub run: Option<PathBuf>,
}

/// What is said of a pair.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Join {
    /// What it is, `ignibyte.join/1`.
    pub format: String,
    /// The two sides.
    pub sides: [Side; 2],
    /// What keeps the two runs from being of one thing.
    pub apart: Vec<String>,
    /// What neither run keeps, with why.
    pub aside: BTreeMap<String, String>,
    /// The cases, in the first side's order, and then what the second has more.
    pub cases: Vec<Joined>,
}

/// One side.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Side {
    /// Its engine.
    pub engine: String,
    /// The digest of its manifest.
    pub manifest: String,
    /// The digest of its run, or none.
    pub run: Option<String>,
    /// The digest of the control that shows its runner can tell a failure, or none.
    pub control: Option<String>,
    /// What is its own, and is not held equal.
    pub own: BTreeMap<String, String>,
    /// The inputs its manifest names as absent.
    pub absent: Vec<Absent>,
    /// Why nothing of it counts.
    pub grounds: Vec<String>,
}

/// An input that is absent from a manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Absent {
    /// Its name.
    pub name: String,
    /// Who owes it.
    pub owner: String,
    /// Why it is absent.
    pub why: String,
    /// What of the run settles it, or none.
    pub settled: Option<String>,
}

/// One case.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Joined {
    /// Its name.
    pub case: String,
    /// What its spec is to the other side.
    pub class: Class,
    /// What came of it on each side.
    pub states: [String; 2],
    /// What is said of the pair.
    pub word: Word,
    /// Why, or where they differ.
    pub why: Vec<String>,
}

/// What a case's spec is to the other side, by its bytes alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Class {
    /// Both have the same.
    Unchanged,
    /// Both have one, and not the same.
    Edited,
    /// The first alone has it.
    Additional,
    /// The second alone has it.
    Unasked,
}

/// What is said of a pair of one case.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Word {
    /// Both passed, and all that was recorded is the same. It is no pass.
    Matched,
    /// Both count, and something is not the same.
    Differs,
    /// It is not known.
    Unverified,
}

/// A side that was read.
struct Given {
    /// Its manifest.
    read: Read,
    /// Its run.
    run: Option<Results>,
    /// What is told of it.
    side: Side,
}

/// Joins `offers`, each with those of `controls` that are its engine's.
///
/// # Errors
///
/// When a file is none of its kind or does not agree with itself, and [`Error::Pair`] when
/// both sides are of one engine, or a control is of neither.
pub fn join(offers: &[Offer; 2], controls: &[PathBuf]) -> Result<Join, Error> {
    let [one, two] = offers;
    let reads = [
        Manifest::read(&one.manifest)?,
        Manifest::read(&two.manifest)?,
    ];
    let engines = reads.each_ref().map(|read| read.manifest.engine.clone());
    if engines[0] == engines[1] {
        return Err(Error::Pair(format!("both are of {}", engines[0])));
    }
    let mut kept: [Vec<Results>; 2] = [Vec::new(), Vec::new()];
    for folder in controls {
        let control = Results::read(folder)?;
        let its = engines.iter().zip(&mut kept);
        let mut its = its.filter(|(engine, _)| **engine == control.run.engine);
        let Some((_, kept)) = its.next() else {
            let engine = &control.run.engine;
            return Err(Error::Pair(format!(
                "a control is of {engine}, and no side is"
            )));
        };
        kept.push(control);
    }
    let mut sides = Vec::new();
    for ((offer, read), controls) in offers.iter().zip(reads).zip(kept) {
        let run = offer.run.as_deref().map(Results::read).transpose()?;
        sides.push(Given::new(read, run, &controls));
    }
    let Ok(sides) = <[Given; 2]>::try_from(sides) else {
        return Err(Error::Pair("a side is missing".to_owned()));
    };
    Ok(of(&sides))
}

/// What is said of the two `sides`.
fn of(sides: &[Given; 2]) -> Join {
    let [one, two] = sides;
    let apart = apart(sides);
    let counts = apart.is_empty() && sides.iter().all(|side| side.side.grounds.is_empty());
    let mut names: Vec<&str> = Vec::new();
    let run = one.run.as_ref().or(two.run.as_ref());
    let order = run.iter().flat_map(|run| &run.run.order);
    names.extend(order.flat_map(|round| round.cases.iter().map(String::as_str)));
    for side in sides {
        let cases = &side.read.manifest.cases;
        names.extend(cases.iter().map(|case| case.name.as_str()));
    }
    let mut known = BTreeSet::new();
    names.retain(|name| known.insert(*name));
    let mut pairs = Pairs::default();
    // The case since which the state of a round is not the same on both sides.
    let mut since: Option<(&str, &str)> = None;
    let mut cases = Vec::new();
    for name in names {
        let round = one.round(name).unwrap_or_default();
        let mut joined = Joined {
            case: name.to_owned(),
            class: class(sides, name),
            states: sides.each_ref().map(|side| side.state(name)),
            word: Word::Unverified,
            why: whys(sides, name),
        };
        let left = since.filter(|(its, _)| counts && *its == round);
        if let Some((_, case)) = left {
            joined
                .why
                .push(format!("the state it began in is not one since {case}"));
        }
        let seen = [one.seen(name), two.seen(name)];
        let mut is_same_after = false;
        if let ([Some(one), Some(two)], true) = (seen, counts && left.is_none()) {
            let found = pairs.compared(one, two);
            is_same_after = found.is_same_after && joined.why.is_empty();
            if !joined.why.is_empty() || !found.unclear.is_empty() {
                // What is known to differ is told beside what is not known.
                joined.why.extend(found.unclear);
                joined.why.extend(found.differs);
            } else if !found.differs.is_empty() {
                joined.word = Word::Differs;
                joined.why = found.differs;
            } else if one.verdict == Verdict::Pass {
                joined.word = Word::Matched;
            } else {
                joined.why = vec!["neither passes".to_owned()];
            }
        }
        if !is_same_after && left.is_none() {
            since = Some((round, name));
        }
        // What nothing on a side counts for is said of the side, and once.
        if !counts && joined.why.is_empty() {
            joined
                .why
                .push("a side does not count, or they are apart".to_owned());
        }
        cases.push(joined);
    }
    let run = run.map(|run| run.run.aside.clone());
    Join {
        format: FORMAT.to_owned(),
        sides: [one.side.clone(), two.side.clone()],
        apart,
        aside: run.unwrap_or_default(),
        cases,
    }
}

/// What the spec of the case `name` is to the other side.
fn class(sides: &[Given; 2], name: &str) -> Class {
    match sides.each_ref().map(|side| side.source(name)) {
        [Some(one), Some(two)] if one == two => Class::Unchanged,
        [Some(_), Some(_)] => Class::Edited,
        [None, _] => Class::Unasked,
        [_, None] => Class::Additional,
    }
}

/// What keeps the two runs from being of one thing, by name.
fn apart(sides: &[Given; 2]) -> Vec<String> {
    let [Some(one), Some(two)] = sides.each_ref().map(|side| side.run.as_ref()) else {
        return Vec::new();
    };
    let mut apart = Vec::new();
    let (ours, theirs) = (&one.run, &two.run);
    let names: BTreeSet<&String> = ours
        .conditions
        .keys()
        .chain(theirs.conditions.keys())
        .collect();
    for name in names {
        match (ours.conditions.get(name), theirs.conditions.get(name)) {
            (Some(one), Some(two)) if one == two => {}
            (Some(one), Some(two)) => {
                apart.push(format!("the {name} is another: {one}, and {two}"));
            }
            _ => apart.push(format!("one side does not say its {name}")),
        }
    }
    if ours.order != theirs.order {
        apart.push("the order of the cases is another".to_owned());
    }
    if one.starts != two.starts {
        apart.push("a round began with another state".to_owned());
    }
    let sorted = |all: &[String]| all.iter().cloned().collect::<BTreeSet<String>>();
    if sorted(&ours.records) != sorted(&theirs.records) {
        apart.push("they do not record the same kinds of effect".to_owned());
    }
    if !ours.aside.keys().eq(theirs.aside.keys()) {
        apart.push("they do not leave the same out".to_owned());
    }
    apart
}

/// What keeps the case `name` from being compared, but for what is said of a whole side.
fn whys(sides: &[Given; 2], name: &str) -> Vec<String> {
    let mut why = Vec::new();
    for side in sides {
        let engine = &side.side.engine;
        let Some(case) = side.case(name) else {
            why.push(format!("{engine} has no such case"));
            continue;
        };
        why.extend(side.lacks(case).map(|lack| format!("{engine}: {lack}")));
    }
    if let [Some(one), Some(two)] = sides.each_ref().map(|side| side.case(name)) {
        let files: BTreeSet<&String> = one.files.iter().chain(&two.files).collect();
        let [ours, theirs] = sides;
        let is_other = |file: &&&String| {
            let one = one.files.contains(**file).then(|| ours.source(file));
            let two = two.files.contains(**file).then(|| theirs.source(file));
            one != two
        };
        let others: Vec<&str> = files
            .iter()
            .filter(is_other)
            .map(|file| file.as_str())
            .collect();
        if !others.is_empty() {
            why.push(format!("another input: {}", others.join(", ")));
        }
        if one.packages != two.packages {
            why.push("it imports other packages".to_owned());
        }
    }
    why
}

impl Given {
    /// The side of the manifest `read` and its `run`, with the `controls` of its engine.
    fn new(read: Read, run: Option<Results>, controls: &[Results]) -> Self {
        let manifest = &read.manifest;
        let digest = format!("sha256:{}", read.sha256);
        let absent: Vec<Absent> = manifest
            .absent
            .iter()
            .map(|one| Absent {
                name: one.name.clone(),
                owner: one.owner.clone(),
                why: one.why.clone(),
                settled: run
                    .as_ref()
                    .filter(|run| run.run.manifest == digest)
                    .and_then(|run| run.run.settles.get(&one.name))
                    .filter(|settled| !settled.trim().is_empty())
                    .cloned(),
            })
            .collect();
        let mut grounds = Vec::new();
        if let Some(day) = &manifest.dated {
            grounds.push(format!("its cases are of {day}, and not its present ones"));
        }
        for one in absent.iter().filter(|one| one.settled.is_none()) {
            grounds.push(format!("absent: {} ({})", one.name, one.owner));
        }
        let mut control = None;
        match &run {
            None => grounds.push("no run was supplied".to_owned()),
            Some(run) => {
                grounds.extend(unfit(run, manifest, &digest));
                grounds.extend(untold(&run.run));
                let same = |one: &&Results| {
                    one.run.own == run.run.own
                        && one.run.conditions == run.run.conditions
                        && one.run.manifest == run.run.manifest
                        && one.run.revision == run.run.revision
                        && one.run.scope == run.run.scope
                };
                let its = controls.iter().filter(same);
                let sound = its.clone().find(|one| one.control().is_ok());
                match (sound, its.count()) {
                    (Some(one), _) => control = Some(one.digest.clone()),
                    (None, 0) => grounds.push(
                        "no control of its own program and conditions was supplied".to_owned(),
                    ),
                    (None, _) => grounds.push("its control shows nothing".to_owned()),
                }
            }
        }
        let side = Side {
            engine: manifest.engine.clone(),
            manifest: digest,
            run: run.as_ref().map(|run| run.digest.clone()),
            control,
            own: run
                .as_ref()
                .map(|run| run.run.own.clone())
                .unwrap_or_default(),
            absent,
            grounds,
        };
        Self { read, run, side }
    }

    /// The case `name` of its manifest.
    fn case(&self, name: &str) -> Option<&Case> {
        let mut cases = self.read.manifest.cases.iter();
        cases.find(|case| case.name == name)
    }

    /// The digest of the file `name` of its case tree.
    fn source(&self, name: &str) -> Option<&str> {
        let mut tree = self.read.manifest.tree.iter();
        let one = tree.find(|source| source.name == name);
        one.map(|source| source.sha256.as_str())
    }

    /// What came of the case `name`.
    fn state(&self, name: &str) -> String {
        match (&self.run, self.case(name)) {
            (_, None) => "no such case".to_owned(),
            (None, _) => "not-run: no run was supplied".to_owned(),
            (Some(run), _) => match run.cases.get(name) {
                Some(state) => state.to_string(),
                None => "not-run: the run does not name it".to_owned(),
            },
        }
    }

    /// What was seen of the case `name`, if it ended.
    fn seen(&self, name: &str) -> Option<&Seen> {
        match self.run.as_ref()?.cases.get(name)? {
            State::Ended(seen) => Some(seen),
            State::Cut(_) | State::Unreached => None,
        }
    }

    /// The round the case `name` is in.
    fn round(&self, name: &str) -> Option<&str> {
        let mut order = self.run.as_ref()?.run.order.iter();
        let is_in = |round: &&Round| round.cases.iter().any(|case| case == name);
        order.find(is_in).map(|round| round.name.as_str())
    }

    /// What its run lacks of `case`.
    fn lacks(&self, case: &Case) -> impl Iterator<Item = String> {
        let mut lacks = Vec::new();
        if self.run.is_none() {
            lacks.push("no run was supplied".to_owned());
        }
        if let Some(run) = &self.run {
            match self.seen(&case.name) {
                Some(seen) => {
                    lacks.extend(seen.unread.iter().map(|what| format!("not kept: {what}")));
                }
                None => lacks.push(self.state(&case.name)),
            }
            if let Some(given) = run.given.get(&case.name) {
                let names: BTreeSet<&String> = given.keys().chain(&case.files).collect();
                let is_other = |name: &&&String| {
                    let its = self.source(name).map(|sum| format!("sha256:{sum}"));
                    !case.files.contains(**name) || its.as_ref() != given.get(**name)
                };
                let others = names.iter().filter(is_other);
                lacks.extend(others.map(|name| format!("it was given another {name}")));
            }
        }
        lacks.into_iter()
    }
}

/// Why nothing of `run` counts for the manifest `manifest`, whose digest is `digest`.
fn unfit(run: &Results, manifest: &Manifest, digest: &str) -> Vec<String> {
    let mut unfit = Vec::new();
    let its = &run.run;
    if its.engine != manifest.engine {
        unfit.push(format!("the run is of {}", its.engine));
    }
    if its.manifest != digest {
        unfit.push("the run is of another manifest".to_owned());
    }
    let is_one = |commit: &str| its.revision == format!("git:{commit}");
    if !manifest.repositories.iter().any(|one| is_one(&one.commit)) {
        unfit.push("the run is of a revision the manifest does not name".to_owned());
    }
    if its.scope != Scope::Application {
        unfit.push("the run is of a fixture, and not of the application".to_owned());
    }
    if its.control.is_some() {
        unfit.push("the run is a control, and no result".to_owned());
    }
    if !run.is_whole {
        unfit.push("the run was cut short".to_owned());
    }
    unfit.extend(run.faults.iter().map(|one| format!("its harness: {one}")));
    let asked: BTreeSet<&String> = manifest.cases.iter().map(|case| &case.name).collect();
    if !run.cases.keys().collect::<BTreeSet<_>>().eq(&asked) {
        unfit.push("the run is not of the manifest's cases".to_owned());
    }
    unfit
}

/// What `run` leaves unsaid that a side must say, though the other leaves it unsaid too.
fn untold(run: &Run) -> Vec<String> {
    let mut untold = Vec::new();
    let is_told = |all: &BTreeMap<String, String>, name: &str| {
        all.get(name).is_some_and(|value| !value.trim().is_empty())
    };
    for name in CONDITIONS {
        if !is_told(&run.conditions, name) {
            untold.push(format!("the run does not say its {name}"));
        }
    }
    for names in OWN {
        if !names.iter().any(|name| is_told(&run.own, name)) {
            untold.push(format!(
                "the run does not say its own {}",
                names.join(" or ")
            ));
        }
    }
    for kind in effects::RECORDS {
        if !run.records.iter().any(|one| one == kind) {
            untold.push(format!("the run does not record {kind}"));
        }
    }
    // What may be left out is fixed: any other thing would be matched by its absence.
    for (name, why) in &run.aside {
        if !effects::ASIDE.iter().any(|(known, _)| known == name) {
            untold.push(format!("the run leaves out {name}"));
        } else if why.trim().is_empty() {
            untold.push(format!("the run does not say why it leaves out {name}"));
        }
    }
    untold
}

impl Join {
    /// Keeps the cases `names` alone, once all were joined.
    ///
    /// # Errors
    ///
    /// [`Error::Pair`] when neither side has one of them.
    pub fn only(&mut self, names: &[String]) -> Result<(), Error> {
        let is_known = |name: &&String| self.cases.iter().any(|one| one.case == **name);
        if let Some(name) = names.iter().find(|name| !is_known(name)) {
            return Err(Error::Pair(format!("neither has the case {name}")));
        }
        self.cases.retain(|one| names.contains(&one.case));
        Ok(())
    }

    /// Whether every case is matched, and there is one.
    #[must_use]
    pub fn is_matched(&self) -> bool {
        !self.cases.is_empty() && self.cases.iter().all(|one| one.word == Word::Matched)
    }

    /// The one text of it.
    ///
    /// # Errors
    ///
    /// [`Error::Failed`] when it cannot be written as JSON.
    pub fn text(&self) -> Result<String, Error> {
        serde_json::to_string_pretty(self)
            .map(|text| format!("{text}\n"))
            .map_err(|error| Error::Failed(format!("the report cannot be written: {error}")))
    }
}

impl fmt::Display for Class {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Unchanged => "unchanged",
            Self::Edited => "edited",
            Self::Additional => "additional",
            Self::Unasked => "unasked",
        })
    }
}

impl fmt::Display for Word {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Matched => "matched",
            Self::Differs => "differs",
            Self::Unverified => "unverified",
        })
    }
}

impl fmt::Display for Join {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for side in &self.sides {
            let word = if side.grounds.is_empty() {
                "counts"
            } else {
                "does not count"
            };
            writeln!(f, "{}: {word}", side.engine)?;
            for ground in &side.grounds {
                writeln!(f, "    {ground}")?;
            }
        }
        for one in &self.apart {
            writeln!(f, "apart: {one}")?;
        }
        for (name, why) in &self.aside {
            writeln!(f, "not compared: {name}: {why}")?;
        }
        let mut words: BTreeMap<Word, usize> = BTreeMap::new();
        let mut classes: BTreeMap<Class, usize> = BTreeMap::new();
        for one in &self.cases {
            let [ours, theirs] = &one.states;
            writeln!(
                f,
                "{} ({}): {}; {ours} | {theirs}",
                one.case, one.class, one.word
            )?;
            for why in &one.why {
                writeln!(f, "    {why}")?;
            }
            *words.entry(one.word).or_default() += 1;
            *classes.entry(one.class).or_default() += 1;
        }
        let words = words.iter().map(|(word, count)| format!("{count} {word}"));
        let classes = classes
            .iter()
            .map(|(class, count)| format!("{count} {class}"));
        writeln!(
            f,
            "{} cases: {}; {}",
            self.cases.len(),
            words.collect::<Vec<_>>().join(", "),
            classes.collect::<Vec<_>>().join(", ")
        )?;
        f.write_str("matched is no pass: a reviewer gives that\n")
    }
}

//! `ignibyte-parity workflow`: a run's record is told whole, and an exchange that was
//! changed, or that lacks a predecessor, is refused though its summary was made again.
//!
//! The native files are written by the engine's own log, on made-up digests.

use std::path::Path;
use std::path::PathBuf;

use ignibyte_parity::workflow;
use ignibyte_parity::workflow::Exchange;
use ignibyte_parity::workflow::Inspected;
use ignibyte_parity::workflow::State;
use rustal_wf::Chain;
use rustal_wf::Event;
use rustal_wf::How;
use rustal_wf::Log;
use rustal_wf::Observation;
use rustal_wf::Passage;
use rustal_wf::Phase;
use rustal_wf::Program;
use rustal_wf::Review;
use rustal_wf::Reviews;
use rustal_wf::Sight;
use rustal_wf::Tried;

use crate::support;

/// The run.
const RUN: &str = "rank-notes";

/// What a person wrote, which no exchange may have.
const PROSE: &str = "Ada Example asked for it, ada@example.test";

/// What a change does to an exchange.
type Change = fn(&mut Exchange) -> Option<()>;

/// What is done to an exchange, by its name, and what is said of it. Each has its summary
/// made again, so that what is asked is more than a digest.
const CHANGED: [(&str, Change, &str); 25] = [
    (
        "no plan",
        |one| {
            one.transitions.remove(3);
            Some(())
        },
        "transition 4 is missing",
    ),
    (
        "the plan's place taken",
        |one| {
            one.transitions.remove(3);
            let places = (1_usize..).zip(&mut one.transitions);
            for (nth, one) in places {
                one.nth = nth;
            }
            Some(())
        },
        "transition 4",
    ),
    (
        "tests of another tree",
        |one| {
            one.observations.first_mut()?.tree = rustal_wf::digest("three");
            Some(())
        },
        "another revision",
    ),
    (
        "no tests at all",
        |one| {
            one.observations.clear();
            one.sources.remove("runs/rank-notes.seen.jsonl")?;
            Some(())
        },
        "does not stand on the last tests",
    ),
    (
        "one thing tried twice",
        |one| {
            let tried = &mut one.observations.last_mut()?.tried;
            tried.push(tried.first()?.clone());
            Some(())
        },
        "one thing twice",
    ),
    (
        "a scenario that the round did not try",
        |one| {
            let tried = &mut one.observations.last_mut()?.tried;
            tried.retain(|one| one.name.starts_with("audit:"));
            Some(())
        },
        "nothing of its attempt shows it",
    ),
    (
        "a check that code did not pass",
        |one| {
            let evidence = &mut one.transitions.get_mut(15)?.evidence;
            evidence.push("check:trace".to_owned());
            Some(())
        },
        "nothing of its attempt shows it",
    ),
    (
        "tests of an attempt that never was",
        |one| {
            let mut later = one.observations.last()?.clone();
            later.attempt = 4;
            later.line = rustal_wf::digest("later");
            one.observations.push(later);
            Some(())
        },
        "and the run has 3",
    ),
    (
        "one line twice",
        |one| {
            let line = one.observations.first()?.line.clone();
            one.observations.get_mut(1)?.line = line;
            Some(())
        },
        "stands twice",
    ),
    (
        "a line of the record for one of the reviews",
        |one| {
            let line = one.transitions.first()?.line.clone();
            one.reviews.first_mut()?.line = line;
            Some(())
        },
        "stands twice",
    ),
    (
        "an attempt written another way",
        |one| {
            let review = one.reviews.last_mut()?;
            "03".clone_into(&mut review.sight.attempt);
            review.name = rustal_wf::requested(3, &review.sight);
            review.decision.as_mut()?.request = review.name.clone();
            Some(())
        },
        "is of no attempt of this run",
    ),
    (
        "tests that failed",
        |one| {
            one.observations.last_mut()?.tried.last_mut()?.held = false;
            Some(())
        },
        "all of them held",
    ),
    (
        "tests by no program",
        |one| {
            one.observations.last_mut()?.programs.clear();
            Some(())
        },
        "name no program",
    ),
    (
        "other pages under the decision",
        |one| {
            one.reviews.last_mut()?.sight.pages = rustal_wf::digest("others");
            Some(())
        },
        "is not named for its place",
    ),
    (
        "an earlier decision on the last request",
        |one| {
            let mut earlier = one.reviews.first()?.decision.clone()?;
            earlier.line = rustal_wf::digest("copied");
            one.reviews.last_mut()?.decision = Some(earlier);
            Some(())
        },
        "is of another",
    ),
    (
        "no reviews at all",
        |one| {
            one.reviews.clear();
            one.sources.remove("runs/rank-notes.review.jsonl")?;
            one.seal.inspection = Inspected::None;
            Some(())
        },
        "does not stand on an acceptance",
    ),
    (
        "a review that nobody finished",
        |one| {
            one.reviews.last_mut()?.decision = None;
            one.seal.inspection = Inspected::Waiting;
            Some(())
        },
        "was not decided",
    ),
    (
        "nobody who decided",
        |one| {
            one.reviews.last_mut()?.decision.as_mut()?.by = rustal_wf::digest("");
            Some(())
        },
        "the digest of nothing",
    ),
    (
        "another base",
        |one| {
            one.base = "d".repeat(40);
            Some(())
        },
        "another base",
    ),
    (
        "another last line",
        |one| {
            one.seal.last = rustal_wf::digest("another");
            Some(())
        },
        "its seal says",
    ),
    (
        "a seal of a run that is open",
        |one| {
            one.transitions.pop()?;
            Some(())
        },
        "its seal says",
    ),
    (
        "an independence nobody showed",
        |one| {
            "established".clone_into(&mut one.seal.independence);
            Some(())
        },
        "its seal says",
    ),
    (
        "a source left out",
        |one| {
            one.sources.remove("runs/rank-notes.seen.jsonl")?;
            Some(())
        },
        "is not named",
    ),
    (
        "a person for an actor",
        |one| {
            PROSE.clone_into(&mut one.transitions.first_mut()?.actor);
            Some(())
        },
        "is no actor",
    ),
    (
        "a sentence for a proof",
        |one| {
            let evidence = &mut one.transitions.get_mut(3)?.evidence;
            evidence.push(PROSE.to_owned());
            Some(())
        },
        "is no name",
    ),
];

/// A run's native files as they are written.
#[derive(Debug, Default)]
struct Native {
    /// The record.
    log: Log,
    /// The reviews.
    reviews: Reviews,
    /// The rounds of tests.
    seen: Chain<Observation>,
    /// The lines of each, in that order.
    texts: [String; 3],
    /// How many lines were written.
    count: usize,
}

impl Native {
    /// The next moment.
    fn now(&mut self) -> String {
        self.count = self.count.saturating_add(1);
        format!("2026-12-31T12:00:{:02}Z", self.count)
    }

    /// Adds `event` to the record.
    fn event(&mut self, event: Event) -> Result<(), String> {
        let at = self.now();
        let line = self.log.add(&at, event);
        let line = line.map_err(|broken| broken.to_string())?;
        let [text, ..] = &mut self.texts;
        text.push_str(&format!("{line}\n"));
        Ok(())
    }

    /// Adds `review` to the reviews.
    fn review(&mut self, review: Review) -> Result<(), String> {
        let at = self.now();
        let line = self.reviews.add(&at, review);
        let line = line.map_err(|broken| broken.to_string())?;
        let [_, text, _] = &mut self.texts;
        text.push_str(&format!("{line}\n"));
        Ok(())
    }

    /// Adds a round of tests on `tree`, whose last scenario `held` or not.
    fn round(&mut self, tree: &str, held: bool) -> Result<(), String> {
        let names = [
            ("scenario:rank-notes/keeps-order", true),
            ("audit:user:/notes", held),
        ];
        let tried = names.map(|(name, held)| Tried {
            name: name.to_owned(),
            held,
            source: None,
            steps: Vec::new(),
        });
        let observation = Observation {
            run: RUN.to_owned(),
            attempt: self.log.attempt(),
            tree: rustal_wf::digest(tree),
            promise: rustal_wf::digest("promise"),
            programs: vec![Program {
                name: "ignibyte".to_owned(),
                version: Some("0.1.0".to_owned()),
                hash: Some(rustal_wf::digest("program")),
            }],
            tried: tried.into(),
        };
        let at = self.now();
        let line = self.seen.add(&at, observation);
        let line = line.map_err(|broken| broken.to_string())?;
        let [_, _, text] = &mut self.texts;
        text.push_str(&format!("{line}\n"));
        Ok(())
    }

    /// Passes `phase` on `tree`, by `proofs`.
    fn pass(&mut self, phase: Phase, tree: &str, proofs: &[&str]) -> Result<(), String> {
        self.event(Event::Passed {
            phase,
            tree: rustal_wf::digest(tree),
            promise: rustal_wf::digest("promise"),
            proofs: proofs.iter().map(|one| (*one).to_owned()).collect(),
        })
    }

    /// Code, a round of tests, Test and Document, on `tree`.
    fn build(&mut self, tree: &str) -> Result<(), String> {
        self.pass(Phase::Code, tree, &["check:clippy"])?;
        self.round(tree, /* held */ true)?;
        self.tested(tree)?;
        self.pass(Phase::Document, tree, &["docs/notes.md"])
    }

    /// Test, on the last round.
    fn tested(&mut self, tree: &str) -> Result<(), String> {
        let last = self.seen.last().unwrap_or_default();
        let link = format!("seen:{last}");
        self.pass(
            Phase::Test,
            tree,
            &["scenario:rank-notes/keeps-order", &link],
        )
    }

    /// Goes back to `phase`.
    fn reopen(&mut self, phase: Phase) -> Result<(), String> {
        self.event(Event::Reopened {
            phase,
            because: PROSE.to_owned(),
        })
    }

    /// Asks for a review of `tree`.
    fn ask(&mut self, tree: &str) -> Result<(), String> {
        let asked = self.reviews.asking(Sight {
            run: RUN.to_owned(),
            base: "b".repeat(40),
            attempt: self.log.attempt().to_string(),
            tree: rustal_wf::digest(tree),
            promise: rustal_wf::digest("promise"),
            pages: rustal_wf::digest(&format!("the pages on {tree}")),
        });
        self.review(asked)
    }

    /// Decides what was asked last.
    fn decide(&mut self, is_accepted: bool) -> Result<(), String> {
        let request = self.reviews.open().unwrap_or_default().to_owned();
        let (by, because) = (PROSE.to_owned(), PROSE.to_owned());
        self.review(if is_accepted {
            Review::Accepted {
                request,
                by,
                how: How::Scripted,
                because,
            }
        } else {
            Review::Refused {
                request,
                by,
                how: How::Attested,
                because,
            }
        })
    }

    /// An app in `folder` with these files.
    fn put(&self, folder: &Path) -> Result<PathBuf, String> {
        let files = ["run", "review", "seen"].into_iter().zip(&self.texts);
        for (kind, text) in files {
            if !text.is_empty() {
                support::put(&folder.join(format!("runs/{RUN}.{kind}.jsonl")), text)?;
            }
        }
        Ok(folder.to_path_buf())
    }
}

/// A run that has begun.
fn begun() -> Result<Native, String> {
    let mut run = Native::default();
    run.event(Event::Begun {
        run: RUN.to_owned(),
        base: "b".repeat(40),
    })?;
    Ok(run)
}

/// A run of three attempts: the first is refused by a reviewer, after a round of tests that
/// failed; the review of the second is interrupted; the third is accepted, and complete.
fn whole() -> Result<Native, String> {
    let mut run = begun()?;
    let passages = vec![Passage {
        address: format!("docs/notes.md \"{PROSE}\""),
        hash: rustal_wf::digest("passage"),
        is_past: false,
        piece: None,
    }];
    run.event(Event::Returned {
        reading: rustal_wf::digest("reading"),
        sitting: PROSE.to_owned(),
        calls: Vec::new(),
        passages,
    })?;
    run.event(Event::Noted {
        note: PROSE.to_owned(),
    })?;
    run.pass(Phase::Plan, "plan", &["check:generated", "asks:review"])?;
    run.event(Event::Held {
        phase: Phase::Code,
        reasons: vec![PROSE.to_owned()],
    })?;
    run.pass(Phase::Code, "one", &["check:clippy"])?;
    run.round("one", /* held */ false)?;
    run.round("one", /* held */ true)?;
    run.tested("one")?;
    let unwritten = format!("no document: {PROSE}");
    run.pass(Phase::Document, "one", &[&unwritten])?;
    run.ask("one")?;
    run.decide(/* is_accepted */ false)?;
    run.reopen(Phase::Code)?;
    run.build("two")?;
    run.ask("two")?;
    run.reopen(Phase::Plan)?;
    run.pass(Phase::Plan, "three", &["check:generated", "asks:review"])?;
    run.build("three")?;
    run.ask("three")?;
    run.decide(/* is_accepted */ true)?;
    let link = format!("review:{}", run.reviews.last().unwrap_or_default());
    run.pass(Phase::Complete, "three", &["check:clippy", &link])?;
    Ok(run)
}

/// Runs `workflow` with `words`.
fn run(words: &[&std::ffi::OsStr]) -> Result<support::Answer, String> {
    let mut all: Vec<&std::ffi::OsStr> = vec!["workflow".as_ref()];
    all.extend(words);
    support::parity(Path::new(support::CRATE), &all)
}

/// The exchange that `workflow project` writes of the app `app`, to `out`.
fn projected(app: &Path, out: &Path) -> Result<support::Answer, String> {
    run(&[
        "project".as_ref(),
        app.as_ref(),
        RUN.as_ref(),
        "--revision".as_ref(),
        "c".repeat(40).as_ref(),
        "--out".as_ref(),
        out.as_ref(),
    ])
}

/// The exchange in `path`.
fn exchange(path: &Path) -> Result<Exchange, String> {
    serde_json::from_str(&support::text(path)?).map_err(|error| error.to_string())
}

/// Writes `exchange` to `path`, its summary made again.
fn forge(path: &Path, mut exchange: Exchange) -> Result<(), String> {
    exchange.summary = workflow::summary(&exchange).map_err(|error| error.to_string())?;
    support::put(path, &exchange.text().map_err(|error| error.to_string())?)
}

#[test]
fn a_run_is_told_whole_and_nothing_a_person_wrote() -> Result<(), String> {
    let root = support::scratch("workflow-whole")?;
    let app = whole()?.put(&root.join("app"))?;
    let out = root.join("whole.json");
    projected(&app, &out)?.done()?;
    let text = support::text(&out)?;
    if ["Ada", "ada@", "asked for it"]
        .into_iter()
        .any(|word| text.contains(word))
    {
        return Err(format!("what a person wrote is in the exchange:\n{text}"));
    }
    let planted = Path::new(support::CRATE).join("planted/workflow");
    support::held(&planted.join("whole.json"), &text)?;
    let read = run(&["read".as_ref(), out.as_ref()])?.done()?;
    support::held(&planted.join("whole.txt"), &read.said)?;
    let again = run(&[
        "read".as_ref(),
        out.as_ref(),
        "--from".as_ref(),
        app.as_ref(),
    ])?;
    if !again.done()?.said.contains("made again") {
        return Err("an exchange must be held to its native record".to_owned());
    }
    let same = run(&["compare".as_ref(), out.as_ref(), out.as_ref()])?.done()?;
    if !same.said.contains("that is no pass") {
        return Err(format!("no difference is no pass: {}", same.said));
    }
    Ok(())
}

#[test]
fn an_exchange_changed_after_it_was_made_is_refused() -> Result<(), String> {
    let root = support::scratch("workflow-changed")?;
    let app = whole()?.put(&root.join("app"))?;
    let out = root.join("whole.json");
    projected(&app, &out)?.done()?;
    let made = exchange(&out)?;
    for (name, change, says) in CHANGED {
        let mut one = made.clone();
        change(&mut one).ok_or_else(|| format!("`{name}` changed nothing"))?;
        let path = root.join("changed.json");
        forge(&path, one)?;
        support::refused(name, &run(&["read".as_ref(), path.as_ref()])?, says)?;
    }
    let mut stale = made.clone();
    stale.sources.insert(
        "runs/rank-notes.run.jsonl".to_owned(),
        rustal_wf::digest("another"),
    );
    let path = root.join("stale.json");
    support::put(&path, &stale.text().map_err(|error| error.to_string())?)?;
    let answer = run(&["read".as_ref(), path.as_ref()])?;
    support::refused("a summary of other content", &answer, "of other content")?;
    // It agrees with itself, and is of no such record.
    forge(&path, stale)?;
    run(&["read".as_ref(), path.as_ref()])?.done()?;
    let from = run(&[
        "read".as_ref(),
        path.as_ref(),
        "--from".as_ref(),
        app.as_ref(),
    ])?;
    support::refused("another record's", &from, "is not the one of this exchange")
}

#[test]
fn a_native_file_that_is_damaged_gives_no_exchange() -> Result<(), String> {
    let root = support::scratch("workflow-native")?;
    let made = whole()?;
    let cases: [(&str, &str, &str, &str); 4] = [
        ("run", "check:generated", "check:clippy", "line"),
        ("review", "scripted", "attested", "line"),
        ("seen", "\"held\":false", "\"held\":true", "line"),
        ("seen", "", "", "does not stand on the last tests"),
    ];
    let places = (0_usize..).zip(cases);
    for (nth, (kind, from, to, says)) in places {
        let folder = root.join(format!("app-{nth}"));
        let app = made.put(&folder)?;
        let path = app.join(format!("runs/{RUN}.{kind}.jsonl"));
        if from.is_empty() {
            std::fs::remove_file(&path).map_err(|error| support::fault(&path, &error))?;
        } else {
            let text = support::text(&path)?;
            support::put(&path, &text.replacen(from, to, 1))?;
        }
        let out = root.join(format!("{nth}.json"));
        support::refused(kind, &projected(&app, &out)?, says)?;
        if out.exists() {
            return Err(format!("{} must not be written", out.display()));
        }
    }
    let out = root.join("elsewhere.json");
    let name = "../elsewhere";
    let answer = run(&[
        "project".as_ref(),
        root.as_ref(),
        name.as_ref(),
        "--out".as_ref(),
        out.as_ref(),
    ])?;
    support::refused(name, &answer, "a run's name is one word")
}

/// A completed run whose passes name `named` each, in the order of the phases.
fn older(named: [&[&str]; 5]) -> Result<Native, String> {
    let mut older = begun()?;
    let phases = [
        Phase::Plan,
        Phase::Code,
        Phase::Test,
        Phase::Document,
        Phase::Complete,
    ];
    let phases = phases.into_iter().zip(named);
    for (phase, proofs) in phases {
        older.pass(phase, "one", proofs)?;
    }
    Ok(older)
}

#[test]
fn a_pass_that_names_nothing_is_told_and_counts_for_nothing() -> Result<(), String> {
    const CODE: &[&str] = &["check:clippy"];
    const DOCS: &[&str] = &["docs/notes.md"];
    const SEEN: &[&str] = &["scenario:rank-notes/keeps-order"];
    let root = support::scratch("workflow-unnamed")?;
    let project = |name: &str, native: &Native| {
        let out = root.join(format!("{name}.json"));
        projected(&native.put(&root.join(name))?, &out).map(|answer| (answer, out))
    };
    // A record that names nothing at all, one whose plan alone does, and others between.
    let read = [
        ("bare", older([&[]; 5])?, 5),
        ("planned", older([CODE, &[], &[], &[], &[]])?, 4),
        ("promised", older([&[], CODE, &[], DOCS, CODE])?, 2),
    ];
    for (name, native, unnamed) in &read {
        let (answer, out) = project(name, native)?;
        answer.done()?;
        let said = run(&["read".as_ref(), out.as_ref()])?.done()?.said;
        let seal = exchange(&out)?.seal;
        let is_told = said.contains(&format!("unrecorded: {unnamed} phases"));
        let is_whole = seal.unnamed.len() + seal.mechanical.len() == 5;
        if seal.unnamed.len() != *unnamed || !is_whole || !is_told {
            return Err(format!("{name}: {unnamed} passes verified nothing: {said}"));
        }
    }
    // What is tested is held to what code names, and no name stands beside `unrecorded`.
    let refused = [
        (
            "nothing of its attempt shows it",
            older([CODE, &[], CODE, DOCS, CODE])?,
        ),
        (
            "of what it also names",
            older([&["unrecorded", "check:clippy"], CODE, SEEN, DOCS, CODE])?,
        ),
        (
            "its record would",
            older([&["asks:review"], CODE, &[], DOCS, CODE])?,
        ),
    ];
    let places = (0_usize..).zip(refused);
    for (nth, (says, native)) in places {
        let (answer, _) = project(&format!("refused-{nth}"), &native)?;
        support::refused(says, &answer, says)?;
    }
    // One that kept its tests has their names, and so has each of its passes.
    let (answer, out) = project("whole", &whole()?)?;
    answer.done()?;
    let made = exchange(&out)?;
    let places = made.seal.mechanical.clone();
    for nth in places {
        let mut one = made.clone();
        let pass = nth
            .checked_sub(1)
            .and_then(|nth| one.transitions.get_mut(nth));
        pass.ok_or("a pass that stands is there")?.evidence = vec!["unrecorded".to_owned()];
        let path = root.join("mute.json");
        forge(&path, one)?;
        support::refused(
            &format!("transition {nth}"),
            &run(&["read".as_ref(), path.as_ref()])?,
            "does not say what it passed on",
        )?;
    }
    // Nor does an older one count as verified, or as named by nothing at all.
    let mut counted = exchange(&root.join("bare.json"))?;
    std::mem::swap(&mut counted.seal.mechanical, &mut counted.seal.unnamed);
    let path = root.join("counted.json");
    forge(&path, counted)?;
    support::refused(
        "counted",
        &run(&["read".as_ref(), path.as_ref()])?,
        "its seal says",
    )?;
    let mut empty = exchange(&root.join("bare.json"))?;
    let first = empty.transitions.get_mut(1).ok_or("a plan is there")?;
    first.evidence.clear();
    forge(&path, empty)?;
    support::refused(
        "empty",
        &run(&["read".as_ref(), path.as_ref()])?,
        "nothing that is named",
    )
}

#[test]
fn a_record_cut_at_its_end_is_open_and_seals_nothing() -> Result<(), String> {
    let root = support::scratch("workflow-cut")?;
    let app = whole()?.put(&root.join("app"))?;
    let out = root.join("whole.json");
    projected(&app, &out)?.done()?;
    let made = exchange(&out)?;
    let record = app.join(format!("runs/{RUN}.run.jsonl"));
    let text = support::text(&record)?;
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let (_, before) = lines.split_last().ok_or("the record has lines")?;
    support::put(&record, &before.concat())?;
    let cut = root.join("cut.json");
    projected(&app, &cut)?.done()?;
    let mut open = exchange(&cut)?;
    if open.seal.state != State::Open || open.seal.mechanical.len() != 4 {
        return Err(format!("the run is at complete, and open: {:?}", open.seal));
    }
    open.seal = made.seal;
    let path = root.join("sealed.json");
    forge(&path, open)?;
    support::refused(
        "a completed seal over an open run",
        &run(&["read".as_ref(), path.as_ref()])?,
        "its seal says that it is completed",
    )
}

#[test]
fn a_run_from_before_its_tests_were_kept_says_so() -> Result<(), String> {
    let root = support::scratch("workflow-older")?;
    let mut older = begun()?;
    older.pass(Phase::Plan, "one", &["check:generated"])?;
    older.pass(Phase::Code, "one", &["check:clippy"])?;
    older.pass(Phase::Test, "one", &["scenario:rank-notes/keeps-order"])?;
    older.pass(Phase::Document, "one", &["docs/notes.md"])?;
    older.pass(Phase::Complete, "one", &["check:clippy"])?;
    let older_path = root.join("older.json");
    projected(&older.put(&root.join("older"))?, &older_path)?.done()?;
    let seal = exchange(&older_path)?.seal;
    if seal.tests != workflow::UNRECORDED || seal.inspection != Inspected::None {
        return Err(format!("what it lacks must be told: {seal:?}"));
    }
    let mut given_up = begun()?;
    given_up.event(Event::Abandoned {
        because: PROSE.to_owned(),
    })?;
    let other = root.join("given-up.json");
    projected(&given_up.put(&root.join("given-up"))?, &other)?.done()?;
    if exchange(&other)?.seal.state != State::Abandoned {
        return Err("a run that was given up is `abandoned`".to_owned());
    }
    let compared = run(&["compare".as_ref(), older_path.as_ref(), other.as_ref()])?;
    if compared.code != Some(1) {
        return Err(format!("two runs that differ are exit 1: {compared:?}"));
    }
    let whole_path = root.join("whole.json");
    projected(&whole()?.put(&root.join("whole"))?, &whole_path)?.done()?;
    let mut fewer = exchange(&whole_path)?;
    // The failed round before the retry: with it gone, the two differ.
    fewer.observations.remove(0);
    let fewer_path = root.join("fewer.json");
    forge(&fewer_path, fewer)?;
    let compared = run(&["compare".as_ref(), whole_path.as_ref(), fewer_path.as_ref()])?;
    let is_told = compared.said.contains("audit:user:/notes failed");
    if compared.code == Some(1) && is_told {
        Ok(())
    } else {
        Err(format!(
            "a round that failed must be compared: {compared:?}"
        ))
    }
}

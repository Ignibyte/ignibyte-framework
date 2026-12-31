//! The commands of `ignibyte wf`.

use std::path::Path;

use rustal_wf::Event;
use rustal_wf::GAPS;
use rustal_wf::Log;
use rustal_wf::Phase;
use rustal_wf::Run;
use rustal_wf::Standing;

use crate::error::Error;
use crate::explain;
use crate::explain::Depth;
use crate::knowledge;
use crate::product;
use crate::specs;
use crate::specs::State;
use crate::workflow::git;
use crate::workflow::phases;
use crate::workflow::phases::Outcome;
use crate::workflow::replay;
use crate::workflow::review;
use crate::workflow::review::Given;
use crate::workflow::seen;
use crate::workflow::store;

/// `ignibyte wf start <name>`: begins a run at plan, from HEAD.
///
/// # Errors
///
/// [`Error::Refused`] when `name` is no spec's name, a run is open, the run
/// is completed, or the app differs from HEAD.
pub(crate) fn start(root: &Path, name: &str) -> Result<Vec<String>, Error> {
    if !product::is_kebab(name, 1) {
        return Err(Error::Refused(format!(
            "`{name}` is not a run's name: it is its spec's, lower-case words joined by `-`"
        )));
    }
    if let Some((run, _)) = store::open(root)? {
        return Err(Error::Refused(format!(
            "the run `{}` is open; complete or abandon it first",
            run.name()
        )));
    }
    let base = git::head(root)?;
    // What an agent says `ignibyte` lacks may be written at any time, and what a
    // newer `ignibyte` writes on the last commit is no change of a run's.
    let changed: Vec<String> = git::changed(root, &base)?
        .into_iter()
        .filter(|path| path != GAPS)
        .collect();
    let replay = replay::replay(root, &base, &changed)?;
    let changed: Vec<String> = changed
        .into_iter()
        .filter(|path| !replay.taken.contains(path))
        .collect();
    if !changed.is_empty() {
        return Err(Error::Refused(format!(
            "the app differs from its last commit, so the run's change could not be told from \
             it; commit or drop:\n  {}",
            changed.join("\n  ")
        )));
    }
    let mut log = store::load(root, name)?;
    let event = Event::Begun {
        run: name.to_owned(),
        base,
    };
    store::add(root, name, &mut log, event)?;
    status(root)
}

/// The open run, its record and the phase it is at.
fn open(root: &Path) -> Result<(Run, Log, Phase), Error> {
    let found = store::open(root)?;
    if let Some((run, log)) = found
        && let Standing::At(phase) = run.standing()
    {
        return Ok((run, log, phase));
    }
    Err(Error::Refused(
        "no run is open; `ignibyte wf start <name>` begins one".to_owned(),
    ))
}

/// `ignibyte wf pass`: runs the checks of the phase the run is at, and
/// records the pass, or why it is held.
///
/// # Errors
///
/// [`Error::Refused`] when no run is open, when the phase is held, and what
/// [`phases::judge`] returns.
pub(crate) fn pass(root: &Path, because: Option<&str>) -> Result<Vec<String>, Error> {
    let (run, log, phase) = open(root)?;
    if because.is_some() && phase != Phase::Document {
        return Err(Error::Refused(format!(
            "`--because` says why no document changed, and the run is at `{phase}`"
        )));
    }
    let passed = judged(root, &run, &log, phase, because);
    if phase == Phase::Complete && passed.is_err() {
        // The checks were run on a done spec, whatever they came to.
        reset(root, run.name())?;
    }
    passed?;
    if phase != Phase::Complete {
        return status(root);
    }
    let beside = [review::path(run.name()), seen::path(run.name())];
    let mut files = vec![store::path(run.name())];
    files.extend(beside.into_iter().filter(|path| root.join(path).exists()));
    let mut out = vec![format!(
        "the run `{}` is complete, and its spec is done; stage the change with {}, then commit it \
         in a command of its own",
        run.name(),
        files.join(", ")
    )];
    out.extend(assumed(root, run.name())?);
    Ok(out)
}

/// Runs the checks of `phase`, and keeps what they came to when the run still stands as
/// `log` has it. A pass is kept only when what it is of is still so.
fn judged(
    root: &Path,
    run: &Run,
    log: &Log,
    phase: Phase,
    because: Option<&str>,
) -> Result<(), Error> {
    match phases::judge(root, run, log, phase, because)? {
        Outcome::Passed {
            tree,
            promise,
            pages,
            proofs,
        } => {
            let event = Event::Passed {
                phase,
                tree: tree.clone(),
                promise: promise.clone(),
                proofs: proofs.clone(),
            };
            store::settle(root, run.name(), log, event, |log| {
                phases::still(root, run, log, phase, (&tree, &pages, &promise, &proofs))
            })
        }
        Outcome::Held(reasons) => {
            let said = reasons.join("\n  ");
            let event = Event::Held { phase, reasons };
            store::settle(root, run.name(), log, event, |_| Ok(()))?;
            Err(Error::Refused(format!("`{phase}` is held:\n  {said}")))
        }
    }
}

/// Opens the spec `name` again, unless another `ignibyte wf` completed its run meanwhile.
fn reset(root: &Path, name: &str) -> Result<(), Error> {
    let log = store::load(root, name)?;
    store::within(root, name, &log, |log| {
        if log.run().map(Run::standing) == Some(Standing::Completed) {
            return Ok(());
        }
        specs::set(root, name, State::Open)
    })
}

/// `ignibyte wf reopen <phase>`: back to plan or code, and the passes from
/// there on are void.
///
/// # Errors
///
/// [`Error::Refused`] when no run is open or `to` is no way back.
pub(crate) fn reopen(root: &Path, to: &str, because: &str) -> Result<Vec<String>, Error> {
    let (run, mut log, _) = open(root)?;
    let phase = match to {
        "plan" => Phase::Plan,
        "code" => Phase::Code,
        _ => {
            return Err(Error::Refused(format!(
                "a run goes back to `plan` or `code`, and not to `{to}`"
            )));
        }
    };
    let event = Event::Reopened {
        phase,
        because: said("because", because)?,
    };
    store::add(root, run.name(), &mut log, event)?;
    specs::set(root, run.name(), State::Open)?;
    status(root)
}

/// `ignibyte wf review ask`: asks for a review of the open run as it is now.
///
/// # Errors
///
/// [`Error::Refused`] when no run is open, and what [`review::ask`] returns.
pub(crate) fn ask(root: &Path) -> Result<Vec<String>, Error> {
    let (run, log, phase) = open(root)?;
    review::ask(root, &run, &log, phase)
}

/// `ignibyte wf review accept` and `refuse`: keeps what somebody decided.
///
/// # Errors
///
/// [`Error::Refused`] when no run is open, and what [`review::decide`] returns.
pub(crate) fn decide(root: &Path, given: &Given<'_>) -> Result<Vec<String>, Error> {
    let (run, log, phase) = open(root)?;
    review::decide(root, &run, &log, phase, given)
}

/// `ignibyte wf note <text>`.
///
/// # Errors
///
/// [`Error::Refused`] when no run is open or the note is empty.
pub(crate) fn note(root: &Path, text: &str) -> Result<Vec<String>, Error> {
    let (run, mut log, phase) = open(root)?;
    let event = Event::Noted {
        note: said("the note", text)?,
    };
    store::add(root, run.name(), &mut log, event)?;
    Ok(vec![format!("noted at `{phase}`")])
}

/// `ignibyte wf abandon`: ends the run unfinished. The app's files stay.
///
/// # Errors
///
/// [`Error::Refused`] when no run is open or no reason is given.
pub(crate) fn abandon(root: &Path, because: &str) -> Result<Vec<String>, Error> {
    let (run, mut log, phase) = open(root)?;
    let event = Event::Abandoned {
        because: said("because", because)?,
    };
    store::add(root, run.name(), &mut log, event)?;
    specs::set(root, run.name(), State::Open)?;
    Ok(vec![format!(
        "the run `{}` is abandoned at `{phase}`; its files are as they were",
        run.name()
    )])
}

/// `text`, which `what` is, when it says something.
fn said(what: &str, text: &str) -> Result<String, Error> {
    if product::says(text) {
        Ok(text.to_owned())
    } else {
        Err(Error::Refused(format!(
            "`{what}` is one line that says something"
        )))
    }
}

/// `ignibyte wf status`: the open run, what happened in it and what its
/// phase passes on.
///
/// # Errors
///
/// What [`store::open`] returns.
pub(crate) fn status(root: &Path) -> Result<Vec<String>, Error> {
    let Some((run, log)) = store::open(root)? else {
        return Ok(vec![
            "no run is open; `ignibyte wf start <name>` begins one".to_owned(),
        ]);
    };
    let Standing::At(phase) = run.standing() else {
        return Ok(Vec::new());
    };
    let mut out = vec![format!("run `{}`, at `{phase}`", run.name())];
    // What came before an abandoned run began again is in its record.
    let events = log.events();
    let from = events
        .iter()
        .rposition(|(_, event)| matches!(event, Event::Begun { .. }))
        .unwrap_or_default();
    out.extend(
        events
            .iter()
            .skip(from)
            .map(|(at, event)| format!("  {at} {}", told(event))),
    );
    if phase > Phase::Plan {
        out.extend(assumed(root, run.name())?);
    }
    if phase > Phase::Code {
        out.extend(unkept(root, run.name())?);
    }
    out.extend(knowledge::standing(root)?);
    out.extend(owing(root));
    out.extend(review::standing(root, &run, &log, phase));
    out.push(format!("`ignibyte wf pass` holds it to: {}", asks(phase)));
    Ok(out)
}

/// The fields everyone who reads a row sees, of each entity the spec `name`
/// is for, and what to do about it; nothing when it is for none.
fn unkept(root: &Path, name: &str) -> Result<Vec<String>, Error> {
    let lines = specs::shown(root, name)?;
    if lines.is_empty() {
        return Ok(lines);
    }
    let head = "whoever may read a row sees each of these fields; one that is for fewer says \
                `read` in the entity's spec:";
    Ok([head.to_owned()]
        .into_iter()
        .chain(lines.into_iter().map(|line| format!("  {line}")))
        .collect())
}

/// What the pages of `docs/` are owed; nothing when they owe nothing.
fn owing(root: &Path) -> Vec<String> {
    match explain::verdict(root, Depth::Quick) {
        Ok(pages) => pages.lines(),
        // Where the run stands is told all the same.
        Err(error) => vec![format!("the pages of `docs/` cannot be held: {error}")],
    }
}

/// What the spec `name` assumes, and what to do about it; nothing when it
/// assumes nothing.
fn assumed(root: &Path, name: &str) -> Result<Vec<String>, Error> {
    let lines = specs::assumed(root, name)?;
    if lines.is_empty() {
        return Ok(lines);
    }
    let head = "nobody said these, and the spec assumes them; tell whoever asked for the change:";
    Ok([head.to_owned()]
        .into_iter()
        .chain(lines.into_iter().map(|line| format!("  {line}")))
        .collect())
}

/// `event` in a line of `status`.
fn told(event: &Event) -> String {
    match event {
        Event::Begun { base, .. } => {
            let short: String = base.chars().take(12).collect();
            format!("begun from {short}")
        }
        Event::Passed { phase, proofs, .. } => {
            format!("`{phase}` passed ({} proofs)", proofs.len())
        }
        Event::Held { phase, reasons } => {
            format!("`{phase}` held: {}", reasons.join("; "))
        }
        Event::Reopened { phase, because } => format!("`{phase}` opened again: {because}"),
        Event::Noted { note } => format!("note: {note}"),
        Event::Explained { says, files } => {
            let mut pages: Vec<&str> = says.iter().map(|said| said.page.as_str()).collect();
            pages.dedup();
            format!(
                "new words in {}, with {} changed since the last",
                pages.join(", "),
                explain::counted(files.len(), "file")
            )
        }
        Event::Read { asked, passages } => format!(
            "asked for {}, and printed {}",
            asked.join(", "),
            explain::counted(passages.len(), "passage")
        ),
        Event::Returned {
            passages, reading, ..
        } if passages.is_empty() => {
            format!("the reading {reading} was named again, which voids it")
        }
        Event::Returned { passages, .. } => {
            let names: Vec<&str> = passages.iter().map(|one| one.address.as_str()).collect();
            format!("came back: {}", names.join(", "))
        }
        Event::Decided { drafts, .. } => {
            let names: Vec<&str> = drafts.iter().map(|one| one.name.as_str()).collect();
            format!("drafted: {}", names.join(", "))
        }
        Event::Abandoned { because } => format!("abandoned: {because}"),
        _ => "an event this `ignibyte` does not know".to_owned(),
    }
}

/// What `phase` passes on, in words.
const fn asks(phase: Phase) -> &'static str {
    match phase {
        Phase::Plan => {
            "a spec of the run's name, open, its record current, each of its questions answered; and \
             no change but in \
             `product/`, `specs/`, `docs/` and `tests/product/`, and what `ignibyte regenerate` \
             writes of a newer `ignibyte`"
        }
        Phase::Code => {
            "every check of `ignibyte check` but the scenarios and the audit, no ruler \
             changed that the spec does not name, and each file that changed explained in \
             `docs/`, as it is now"
        }
        Phase::Test => "the scenarios and the audit, on the app as code passed on it",
        Phase::Document => {
            "a change to `docs/` or `README.md`, or `--because <why>` when no reader needs one"
        }
        Phase::Complete => {
            "every check of code once more, and an accepted review where the spec asks for one \
             or somebody did; `ignibyte wf pass` itself sets the spec done"
        }
    }
}

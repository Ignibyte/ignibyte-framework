//! What nobody knows the outcome of, and that settled. Nothing is ever started for it.

use std::path::Path;

use ignibyte_pair::files;
use ignibyte_pair::files::There;
use ignibyte_project::Refusal;
use ignibyte_project::Word as Its;
use serde_json::json;

use crate::engines::Engines;
use crate::fault::Fault;
use crate::fault::Word;
use crate::fault::usage;
use crate::home::Home;
use crate::ledger;
use crate::ledger::BY_LOOK;
use crate::ledger::BY_PERSON;
use crate::ledger::Entry;
use crate::ledger::Ledger;
use crate::ledger::Settled;
use crate::ledger::View;
use crate::ledger::core;
use crate::ledger::core::Look;
use crate::ledger::core::Outcome;
use crate::said;
use crate::said::Told;

/// What a person says of a request.
#[derive(Debug, Clone)]
pub struct Verdict {
    /// Whether it was done.
    pub is_done: bool,
    /// Why they say so.
    pub because: String,
}

/// What is so of the open request `entry`, in a line or more.
fn told(entry: &Entry) -> String {
    let its = &entry.begun;
    let mut lines = vec![format!(
        "{}: `{}` of {}, by {} of `{}`, {} s ago",
        its.id.escape_debug(),
        its.operation,
        its.root.display(),
        its.release,
        its.engine,
        ledger::now().saturating_sub(its.at)
    )];
    if let Some(name) = &its.asked_by {
        lines.push(format!("  asked by {}", name.escape_debug()));
    }
    lines.push(match core::look(entry.runs, has_started(entry)) {
        Look::Busy => "  a program of it still runs".to_owned(),
        Look::NotDone => "  nothing of it was started".to_owned(),
        Look::Ask => match entry.answered.as_ref().and_then(|one| one.says.as_ref()) {
            Some(says) => format!("  it ended, and its answer does not settle it: {says}"),
            None => "  it ended, and no answer that settles it was kept".to_owned(),
        },
    });
    lines.join("\n")
}

/// Whether a program was ever to be started for `entry`.
fn has_started(entry: &Entry) -> bool {
    entry.is_started || entry.answered.is_some()
}

/// Every request of the installation that is open.
///
/// # Errors
///
/// What reading one refuses.
pub fn pending(home: &Home) -> Result<Told, Fault> {
    let open = Ledger::of(home).view()?.open()?;
    let all: Vec<_> = open.iter().map(said::kept).collect();
    let lines: Vec<String> = open.iter().map(told).collect();
    Ok(Told {
        text: format!(
            "{:#}",
            json!({ "schema": "ignibyte.operations/1", "open": all })
        ),
        summary: if lines.is_empty() {
            "nothing is open".to_owned()
        } else {
            lines.join("\n")
        },
        fault: None,
    })
}

/// Looks at the request `id`, and settles it: by itself when nothing was ever started for it, else
/// by the `verdict` of a person. A new project is done only when it is whole, and not done only
/// when it is not there.
///
/// # Errors
///
/// `usage` for an id there is none of, for a verdict with no reason, and for a verdict that is another than the one that
/// stands; `busy` while a program of it runs; `unsettled` when a person has to say; what is wrong
/// with a new project that is said to be done; and `exists` for one that is said not to be.
pub fn reconcile(home: &Home, id: &str, verdict: Option<&Verdict>) -> Result<Told, Fault> {
    // Before anything is written: a settlement with no reason would be one that there cannot be.
    if verdict.is_some_and(|one| one.because.trim().is_empty()) {
        return Err(usage("`--because` says how you know, in a word or more"));
    }
    let ledger = Ledger::of(home);
    let none = || usage(format!("no request was ever `{}`", id.escape_debug()));
    // The files of the project are read before the folder is held, for that may take long.
    let begun = ledger.view()?.find(id)?.ok_or_else(none)?.begun;
    let changed = ledger::changed(&begun.root, begun.files.as_ref());
    // From here to the settlement nobody begins or settles anything, so what is seen is so.
    let alone = ledger.alone()?;
    let entry = alone.find(id)?.ok_or_else(none)?;
    let outcome = entry.outcome();
    if outcome != Outcome::Uncertain {
        let is_other = verdict.is_some_and(|one| one.is_done != (outcome == Outcome::Done));
        if is_other {
            return Err(usage(format!(
                "`{}` was settled as {}, and that is for good",
                id.escape_debug(),
                outcome.as_str()
            )));
        }
        return Ok(settled(&entry));
    }
    let is_done = verdict.is_some_and(|one| one.is_done);
    match core::look(entry.runs, has_started(&entry)) {
        Look::Busy => {
            return Err(Refusal::new(
                Its::Busy,
                format!(
                    "a program of `{}` still runs; ask again when it is over",
                    id.escape_debug()
                ),
            )
            .into());
        }
        Look::NotDone if is_done => {
            return Err(usage(format!(
                "nothing was ever started for `{}`, so it was not done",
                id.escape_debug()
            )));
        }
        Look::NotDone => {
            return settle(&alone, &entry, Outcome::NotDone, None, None);
        }
        Look::Ask => {}
    }
    let Some(verdict) = verdict else {
        return Ok(Told {
            text: format!(
                "{:#}",
                json!({ "request": said::kept(&entry), "changed": changed })
            ),
            summary: format!("{}\n{}", told(&entry), found(&entry, changed.as_deref())),
            fault: Some(Fault::new(
                Word::Unsettled,
                "look at what it may have done, then say `--as done` or `--as not-done`, with \
                 `--because`",
            )),
        });
    };
    let project = if entry.begun.operation == "create" {
        newly(home, &entry, verdict.is_done)?
    } else {
        entry.begun.project.clone()
    };
    let outcome = if verdict.is_done {
        Outcome::Done
    } else {
        Outcome::NotDone
    };
    let verdict = (verdict.because.as_str(), project);
    settle(&alone, &entry, outcome, Some(verdict), changed)
}

/// Holds what a person says of the new project of `entry` to what is there, and gives its id. A
/// place that cannot be looked at is not known to be empty.
fn newly(home: &Home, entry: &Entry, is_done: bool) -> Result<Option<String>, Fault> {
    let its = &entry.begun;
    let root: &Path = &its.root;
    if !is_done {
        return match files::there(root)? {
            There::Nothing => Ok(None),
            There::Folder | There::File | There::Link => Err(Refusal::new(
                Its::Exists,
                format!(
                    "{} is there, so it is not as if nothing was done; move it away first",
                    root.display()
                ),
            )
            .into()),
        };
    }
    let engines = Engines::of(home)?;
    let reading = engines.project(root, Some(&its.engine), /* is_locked */ true)?;
    let provider = (&reading.engine, &reading.revision, &reading.document);
    if reading.root == root && provider == (&its.engine, &its.release, &its.document) {
        return Ok(Some(reading.id));
    }
    Err(Refusal::new(
        Its::NoProject,
        format!(
            "{} is recorded with {} of the document {}, and {} was to be, with {} of {}",
            reading.root.display(),
            reading.revision,
            reading.document,
            root.display(),
            its.release,
            its.document
        ),
    )
    .into())
}

/// What is seen of the project's own files, and what is not.
fn found(entry: &Entry, changed: Option<&[String]>) -> String {
    let unseen = "a database, a cache and any other place outside the project's own files are not \
                  looked at";
    let seen = match changed {
        None if entry.begun.operation == "create" => match files::there(&entry.begun.root) {
            Ok(There::Nothing) => "  nothing is at its folder".to_owned(),
            Ok(There::Folder | There::File | There::Link) => {
                "  something is at its folder".to_owned()
            }
            Err(why) => format!("  what is at its folder is not known: {why}"),
        },
        None => "  the project's own files cannot be compared".to_owned(),
        Some([]) => "  the project's own files are as they were".to_owned(),
        Some(all) => all
            .iter()
            .map(|path| format!("  changed {path}"))
            .collect::<Vec<_>>()
            .join("\n"),
    };
    format!("{seen}\n  {unseen}")
}

/// Keeps what came of `entry`: by the `verdict` of a person, why and of which project, or by what
/// was seen.
fn settle(
    alone: &View<'_>,
    entry: &Entry,
    outcome: Outcome,
    verdict: Option<(&str, Option<String>)>,
    changed: Option<Vec<String>>,
) -> Result<Told, Fault> {
    let its = Settled {
        outcome: outcome.as_str().to_owned(),
        by: if verdict.is_some() {
            BY_PERSON
        } else {
            BY_LOOK
        }
        .to_owned(),
        because: verdict.as_ref().map(|(because, _)| (*because).to_owned()),
        project: verdict.and_then(|(_, project)| project),
        changed,
        ..Settled::default()
    };
    match alone.settle(&entry.key, its) {
        Ok(()) => {}
        // Another was first, and theirs stands.
        Err(why) if why.word() == Its::Exists => {
            return Err(Refusal::new(
                Its::Changed,
                format!(
                    "`{}` was settled meanwhile; ask again to see how",
                    entry.begun.id.escape_debug()
                ),
            )
            .into());
        }
        Err(why) => return Err(why.into()),
    }
    let now = alone.find(&entry.begun.id)?;
    Ok(settled(now.as_ref().unwrap_or(entry)))
}

/// What is said of `entry`, which is settled.
fn settled(entry: &Entry) -> Told {
    let how = entry.settled.as_ref();
    let by = match how.map(|one| (one.by.as_str(), one.because.as_deref())) {
        Some((_, Some(because))) => format!("by a person, because {because}"),
        Some((BY_LOOK, _)) => "for nothing was ever started".to_owned(),
        _ => "by its own answer".to_owned(),
    };
    Told {
        text: format!("{:#}", said::kept(entry)),
        summary: format!(
            "`{}` of {} is settled as {}, {by}",
            entry.begun.id.escape_debug(),
            entry.begun.root.display(),
            entry.outcome().as_str()
        ),
        fault: None,
    }
}

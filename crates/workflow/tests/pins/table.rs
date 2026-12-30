//! The laws against their Lean model (`lean/Laws/Run.lean`).
//!
//! `lean/table.txt` is the model, told: every run it can reach from nothing,
//! and what becomes of it on each event. This tells the Rust's the same way.
//! The laws ask of two hashes only whether they are the same, so two trees and
//! two promises show each case, and a difference anywhere is a line that
//! differs.

use std::fs;
use std::path::Path;

use rustal_wf::Broken;
use rustal_wf::Event;
use rustal_wf::Phase;
use rustal_wf::Run;
use rustal_wf::Standing;

/// The phases, in their order.
const PHASES: [Phase; 5] = [
    Phase::Plan,
    Phase::Code,
    Phase::Test,
    Phase::Document,
    Phase::Complete,
];

#[test]
fn the_laws_are_their_lean_model() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../lean/table.txt");
    let model = fs::read_to_string(&path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let rust = told();
    let mut run = "";
    for (nth, (model, rust)) in model.lines().zip(rust.lines()).enumerate() {
        if model != rust {
            let line = nth.saturating_add(1);
            return Err(format!(
                "lean/table.txt:{line}: {run}\n  the model: {model}\n  the Rust:  {rust}\n\
                 change `crates/workflow/src/run.rs` or `lean/Laws/Run.lean`, so that both \
                 keep one law, then `just table`"
            ));
        }
        if !model.starts_with(' ') {
            run = model;
        }
    }
    if model == rust {
        Ok(())
    } else {
        Err(format!(
            "the model tells {} lines and the Rust {}: one reaches a run the other does not",
            model.lines().count(),
            rust.lines().count()
        ))
    }
}

/// Every run the laws can reach from nothing, with what becomes of it on each
/// event, in the order `lean/Table.lean` tells them.
fn told() -> String {
    let events = events();
    let mut out = String::new();
    let mut seen: Vec<Option<Run>> = vec![None];
    let mut next = 0;
    while let Some(run) = seen.get(next).cloned() {
        next += 1;
        out.push_str(&format!("{}:\n", run_name(run.as_ref())));
        for (name, event) in &events {
            let becomes = match Run::after(run.clone(), event) {
                Ok(after) => {
                    let becomes = run_name(Some(&after));
                    let after = Some(after);
                    if !seen.contains(&after) {
                        seen.push(after);
                    }
                    becomes
                }
                Err(law) => format!("refused: {}", law_name(&law)),
            };
            out.push_str(&format!("  {name} -> {becomes}\n"));
        }
    }
    out
}

/// Every event there is, with its name, less the words the laws do not read.
fn events() -> Vec<(String, Event)> {
    let mut events = vec![(
        "begun".to_owned(),
        Event::Begun {
            run: String::new(),
            base: String::new(),
        },
    )];
    for phase in PHASES {
        for tree in ["tree-0", "tree-1"] {
            for promise in ["promise-0", "promise-1"] {
                events.push((
                    format!("passed {phase} {tree} {promise}"),
                    Event::Passed {
                        phase,
                        tree: tree.to_owned(),
                        promise: promise.to_owned(),
                        proofs: Vec::new(),
                    },
                ));
            }
        }
    }
    events.extend(PHASES.map(|phase| {
        let reasons = Vec::new();
        (format!("held {phase}"), Event::Held { phase, reasons })
    }));
    events.extend(PHASES.map(|phase| {
        let because = String::new();
        (
            format!("reopened {phase}"),
            Event::Reopened { phase, because },
        )
    }));
    events.push((
        "noted".to_owned(),
        Event::Noted {
            note: String::new(),
        },
    ));
    events.push((
        "explained".to_owned(),
        Event::Explained {
            says: Vec::new(),
            files: Vec::new(),
        },
    ));
    events.push((
        "read".to_owned(),
        Event::Read {
            asked: Vec::new(),
            passages: Vec::new(),
        },
    ));
    events.push((
        "returned".to_owned(),
        Event::Returned {
            reading: String::new(),
            sitting: String::new(),
            calls: Vec::new(),
            passages: Vec::new(),
        },
    ));
    events.push((
        "decided".to_owned(),
        Event::Decided {
            sitting: None,
            drafts: Vec::new(),
        },
    ));
    events.push((
        "abandoned".to_owned(),
        Event::Abandoned {
            because: String::new(),
        },
    ));
    events
}

/// A run, as the table names it.
fn run_name(run: Option<&Run>) -> String {
    let Some(run) = run else {
        return "nothing".to_owned();
    };
    let standing = match run.standing() {
        Standing::At(phase) => format!("at {phase}"),
        Standing::Completed => "completed".to_owned(),
        Standing::Abandoned => "abandoned".to_owned(),
    };
    format!(
        "{standing} {} {} {}",
        run.promise().unwrap_or("no-promise"),
        run.tree().unwrap_or("no-tree"),
        if run.planned() {
            "planned"
        } else {
            "unplanned"
        }
    )
}

/// A law, as the table names it. One the model has not is told by its own
/// words, which no line of the model has.
fn law_name(law: &Broken) -> String {
    match law {
        Broken::NotBegun => "NotBegun".to_owned(),
        Broken::AlreadyBegun => "AlreadyBegun".to_owned(),
        Broken::Ended => "Ended".to_owned(),
        Broken::OutOfOrder { given, at } => format!("OutOfOrder {given} {at}"),
        Broken::OtherTree(phase) => format!("OtherTree {phase}"),
        Broken::OtherPromise(phase) => format!("OtherPromise {phase}"),
        Broken::NoWayBack(phase) => format!("NoWayBack {phase}"),
        Broken::Line(_) | _ => law.to_string(),
    }
}

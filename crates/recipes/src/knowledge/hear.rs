//! What `ignibyte` does when a hook of a client calls: it keeps what was told, hands
//! a page over, tells which page came back and which draft was written, and by whom.

use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;
use std::time::Instant;

use rustal_wf::Draft;
use rustal_wf::Event;
use serde_json::Value;

use crate::error::Error;
use crate::knowledge::deliver;
use crate::knowledge::drafts;
use crate::knowledge::judge;
use crate::knowledge::log::Act;
use crate::knowledge::log::Call;
use crate::knowledge::log::Client;
use crate::knowledge::log::Entry;
use crate::knowledge::log::Log;
use crate::knowledge::log::What;
use crate::knowledge::log::Who;
use crate::knowledge::open::Open;
use crate::knowledge::payload;
use crate::knowledge::report;
use crate::knowledge::report::Look;
use crate::knowledge::report::State;
use crate::knowledge::scope::Sources;

/// How long a hook waits for the answer a call is in to end.
const PATIENCE: Duration = Duration::from_secs(5);

/// How long it waits before it looks again.
const PAUSE: Duration = Duration::from_millis(25);

/// How long a session may be silent before its calls are taken for dead, in
/// nanoseconds.
const SILENCE: u128 = 600_000_000_000;

/// Why a call that names a page is refused.
const UNSHOWN: &str = "this does not show that the page came. Read it again.";

/// What an agent is told once a call is over.
#[derive(Debug, Default)]
pub(crate) struct Heard {
    /// The page, when one is handed over, or why none is: all the hook then says.
    pub(crate) page: Option<String>,
    /// What else it should know.
    pub(crate) notices: Vec<String>,
}

/// Keeps that the call of `payload` is about to be made. One of Codex that names a
/// page waits here until the answer it is in has ended.
///
/// # Errors
///
/// [`Error::Blocked`] for one that does not show that its page came, and what the
/// log and the run's record return.
pub(crate) fn before(root: &Path, payload: &Value) -> Result<(), Error> {
    let mut log = Log::open(root)?;
    let Some(what) = payload::read(payload, &log.entries) else {
        return Ok(());
    };
    let named = match &what {
        What::Before {
            call:
                Call {
                    client: Client::Codex,
                    id,
                    ..
                },
            act: Act::Took,
            ..
        } => Some(id.clone().unwrap_or_default()),
        _ => None,
    };
    let at = log.add(what)?;
    settle(root, &mut log, at)?;
    drop(log);
    let Some(id) = named else {
        return Ok(());
    };
    let began = Instant::now();
    loop {
        let mut log = Log::open(root)?;
        let at = log.entries.iter().position(
            |entry| matches!(&entry.what, What::Before { call, .. } if call.id.as_ref() == Some(&id)),
        );
        match at.map_or(Look::Void, |at| report::look(&log.entries, at)) {
            Look::Answer(answer) => {
                log.add(What::Admitted {
                    id,
                    request: answer.request,
                    attempt: answer.attempt,
                    response: answer.response,
                })?;
                return Ok(());
            }
            Look::Wait if began.elapsed() < PATIENCE => {}
            Look::Wait | Look::Void => return Err(Error::Blocked(UNSHOWN.to_owned())),
        }
        // The hook that tells of the end needs the log.
        drop(log);
        std::thread::sleep(PAUSE);
    }
}

/// Keeps that the call of `payload` was refused, so that nothing waits for its end.
///
/// # Errors
///
/// What the log returns.
pub(crate) fn refused(root: &Path, payload: &Value) -> Result<(), Error> {
    let id = payload.get("tool_use_id").and_then(Value::as_str);
    let id = id.map(str::to_owned);
    Log::open(root)?.add(What::Closed { id }).map(|_| ())
}

/// Keeps what `payload` tells, and says what the agent is told of it.
///
/// # Errors
///
/// What the log and the run's record return.
pub(crate) fn after(root: &Path, payload: &Value) -> Result<Heard, Error> {
    let mut out = Heard::default();
    let mut log = Log::open(root)?;
    let Some(mut what) = payload::read(payload, &log.entries) else {
        return Ok(out);
    };
    if let What::After { call, delivery, .. } = &mut what {
        let act = log
            .entries
            .iter()
            .rev()
            .find_map(|entry| match &entry.what {
                What::Before {
                    call: other, act, ..
                } if other.id == call.id => Some(act.clone()),
                _ => None,
            });
        match act {
            Some(Act::Read) if call.client == Client::Codex => {
                let response = payload.get("tool_response");
                let response = response.map(Value::to_string).unwrap_or_default();
                match deliver::deliver(root, &log.entries, call, &response) {
                    Ok((text, one)) => {
                        *delivery = Some(one);
                        out.page = Some(text);
                    }
                    Err(error) => {
                        out.page = Some(format!(
                            "ignibyte: nothing was handed over: {error}. What the command printed \
                             may be cut, and earns nothing."
                        ));
                    }
                }
            }
            Some(Act::Loud) => out.notices.push(
                "`ignibyte wf read` counts when it is a command of its own: nothing before or after \
                 it, no pipe, no other shell and not in the background. Read it again so."
                    .to_owned(),
            ),
            _ => {}
        }
    }
    let at = log.add(what)?;
    if settle(root, &mut log, at)? {
        out.notices.extend(judge::waits(root, None)?.map(|reason| {
            format!("a draft of the plan was written before what it rests on came back: {reason}")
        }));
    }
    Ok(out)
}

/// Sees which drafts there are as `wf pass` begins, and says of those whose call is
/// not over that they cannot be judged yet.
///
/// # Errors
///
/// What the log and the run's record return.
pub(crate) fn observe(root: &Path) -> Result<Option<String>, Error> {
    let mut log = Log::open(root)?;
    let at = log.entries.len();
    settle(root, &mut log, at)?;
    let is_settled = |at: &str| {
        log.entries
            .iter()
            .any(|entry| matches!(&entry.what, What::Settled { seen } if seen == at))
    };
    let Some(open) = Open::of(root)? else {
        return Ok(None);
    };
    let id = open.id();
    let waits = log.entries.iter().any(|entry| {
        matches!(&entry.what, What::Seen { run, .. } if *run == id) && !is_settled(&entry.at)
    });
    Ok(waits.then(|| {
        "a draft was written by a call that is not over; run `ignibyte wf pass` in a call of its \
         own"
        .to_owned()
    }))
}

/// Whether any client's hook was heard from before a call.
///
/// # Errors
///
/// What the log returns.
pub(crate) fn is_heard(root: &Path) -> Result<bool, Error> {
    let log = Log::open(root)?;
    let mut entries = log.entries.iter();
    Ok(entries.any(|entry| matches!(entry.what, What::Before { .. })))
}

/// Puts in the record of the open run what `log` shows, as the entry at `at` came:
/// the drafts that are new, and the pages that came back. Whether a draft is new.
fn settle(root: &Path, log: &mut Log, at: usize) -> Result<bool, Error> {
    let Some(mut open) = Open::of(root)? else {
        log.trim()?;
        return Ok(false);
    };
    let is_new = see(root, log, &mut open, at)?;
    decided(root, log, &mut open)?;
    returned(root, log, &mut open)?;
    Ok(is_new)
}

/// Sees the drafts no entry and no event of the run has yet, and which calls ran.
fn see(root: &Path, log: &mut Log, open: &mut Open, at: usize) -> Result<bool, Error> {
    let run = open.id();
    let sources = Sources::of(root, open.run.base())?;
    let mut new = drafts::present(root, open, &sources)?;
    let is_same = |one: &Draft, other: &Draft| one.name == other.name && one.form == other.form;
    let mut known: Vec<&Draft> = Vec::new();
    for (_, event) in open.events() {
        if let Event::Decided { drafts, .. } = event {
            known.extend(drafts);
        }
    }
    for entry in &log.entries {
        if let What::Seen {
            run: of, drafts, ..
        } = &entry.what
            && *of == run
        {
            known.extend(drafts);
        }
    }
    new.retain(|one| !known.iter().any(|other| is_same(one, other)));
    if new.is_empty() {
        return Ok(false);
    }
    let calls = writers(&log.entries, at);
    if calls.is_empty() {
        let event = Event::Decided {
            sitting: None,
            drafts: new,
        };
        open.add(root, event)?;
    } else {
        log.add(What::Seen {
            run,
            drafts: new,
            calls,
        })?;
    }
    Ok(true)
}

/// The calls of `log` that ran as the entry at `at` came.
fn running(log: &[Entry], at: usize) -> Vec<(usize, &Call, &Act)> {
    let mut out: Vec<(usize, &Call, &Act)> = Vec::new();
    let entries = log.iter().enumerate().take(at);
    for (place, entry) in entries {
        match &entry.what {
            What::Before { call, act, .. } => out.push((place, call, act)),
            What::After { call, .. } => out.retain(|(_, one, _)| one.id != call.id),
            What::Closed { id } => out.retain(|(_, one, _)| one.id != *id),
            What::Interrupted { session }
            | What::Ended {
                session,
                is_new: true,
            } => out
                .retain(|(_, one, _)| one.who.as_ref().map(|who| &who.session) != session.as_ref()),
            _ => {}
        }
    }
    out
}

/// The ids of the calls that may have written what is new as the entry at `at` came.
/// None when no call ran, or those of two agents did.
fn writers(log: &[Entry], at: usize) -> Vec<String> {
    let heard = |who: &Who| {
        let of = log.iter().rev().find(|entry| match &entry.what {
            What::Before { call, .. } | What::After { call, .. } => call
                .who
                .as_ref()
                .is_some_and(|one| one.session == who.session),
            What::Asked { request } | What::Answered { request, .. } => {
                let one = request.who.as_ref();
                one.is_some_and(|one| one.session == who.session)
            }
            _ => false,
        });
        of.map_or(0, Entry::nanoseconds)
    };
    let last = log.last().map_or(0, Entry::nanoseconds);
    let calls: Vec<&Call> = running(log, at)
        .into_iter()
        .filter(|(_, _, act)| matches!(act, Act::Loud | Act::Other))
        .map(|(_, call, _)| call)
        .filter(|call| {
            let who = call.who.as_ref();
            who.is_none_or(|who| last.saturating_sub(heard(who)) < SILENCE)
        })
        .collect();
    let first = calls.first().and_then(|call| call.who.as_ref());
    if first.is_none() || calls.iter().any(|call| call.who.as_ref() != first) {
        return Vec::new();
    }
    calls.iter().filter_map(|call| call.id.clone()).collect()
}

/// Tells of each draft whose calls are over which sitting wrote it.
fn decided(root: &Path, log: &mut Log, open: &mut Open) -> Result<(), Error> {
    let run = open.id();
    let mut over: Vec<(String, Option<String>, Vec<Draft>)> = Vec::new();
    for entry in &log.entries {
        let What::Seen {
            run: of,
            drafts,
            calls,
        } = &entry.what
        else {
            continue;
        };
        let is_settled = log
            .entries
            .iter()
            .any(|other| matches!(&other.what, What::Settled { seen } if *seen == entry.at));
        if *of != run || is_settled {
            continue;
        }
        let states: Vec<Option<(usize, &Who, State)>> =
            calls.iter().map(|id| written(&log.entries, id)).collect();
        if states
            .iter()
            .flatten()
            .any(|(.., state)| *state == State::Open)
        {
            continue;
        }
        let sittings: Option<BTreeSet<String>> = states
            .into_iter()
            .map(|one| match one {
                Some((at, who, State::Done(_))) => Some(report::sitting(&log.entries, at, who)),
                _ => None,
            })
            .collect();
        let sitting = sittings
            .filter(|all| all.len() == 1)
            .and_then(|all| all.into_iter().next());
        over.push((entry.at.clone(), sitting, drafts.clone()));
    }
    for (seen, sitting, drafts) in over {
        open.add(root, Event::Decided { sitting, drafts })?;
        log.add(What::Settled { seen })?;
    }
    Ok(())
}

/// Where the call `id` begins, whose it is and how it stands.
fn written<'log>(log: &'log [Entry], id: &str) -> Option<(usize, &'log Who, State)> {
    log.iter()
        .enumerate()
        .find_map(|(at, entry)| match &entry.what {
            What::Before { call, .. } if call.id.as_deref() == Some(id) => {
                Some((at, call.who.as_ref()?, report::state(log, at)))
            }
            _ => None,
        })
}

/// Tells of each page that came back, once no call its agent began before that could
/// still show to have written a draft.
fn returned(root: &Path, log: &mut Log, open: &mut Open) -> Result<(), Error> {
    let run = open.id();
    let taken: Vec<(String, String)> = log
        .entries
        .iter()
        .filter_map(|entry| match &entry.what {
            What::Taken { reading, name } => Some((reading.clone(), name.clone())),
            _ => None,
        })
        .collect();
    let mut came = Vec::new();
    let entries = log.entries.iter().enumerate();
    for (at, entry) in entries {
        let What::Before {
            act: Act::Took,
            names,
            ..
        } = &entry.what
        else {
            continue;
        };
        if names
            .iter()
            .all(|name| taken.iter().any(|(_, one)| one == name))
        {
            continue;
        }
        let receipts = report::receipts(&log.entries, at);
        let Some(who) = receipts.first().map(|one| one.who.clone()) else {
            continue;
        };
        let State::Done(done) = report::state(&log.entries, at) else {
            continue;
        };
        let waits =
            running(&log.entries, log.entries.len())
                .into_iter()
                .any(|(place, call, act)| {
                    place < done
                        && call.who.as_ref() == Some(&who)
                        && matches!(act, Act::Loud | Act::Other)
                });
        if waits {
            continue;
        }
        let sitting = report::sitting(&log.entries, at, &who);
        for one in receipts {
            if one.printed.run == run && !taken.iter().any(|(_, name)| *name == one.name) {
                came.push((one, sitting.clone()));
            }
        }
    }
    for (one, sitting) in came {
        let event = Event::Returned {
            reading: one.printed.reading.clone(),
            sitting,
            calls: one.calls.iter().map(|id| rustal_wf::digest(id)).collect(),
            passages: one.printed.passages,
        };
        open.add(root, event)?;
        log.add(What::Taken {
            reading: one.printed.reading,
            name: one.name,
        })?;
    }
    for (reading, name) in taken {
        let namings = log.entries.iter().filter(
            |entry| matches!(&entry.what, What::Before { names, .. } if names.contains(&name)),
        );
        let is_void = log
            .entries
            .iter()
            .any(|entry| matches!(&entry.what, What::Voided { reading: one } if *one == reading));
        let is_own = open.events().iter().any(
            |(_, event)| matches!(event, Event::Returned { reading: one, .. } if *one == reading),
        );
        if namings.count() > 1 && !is_void && is_own {
            // Told of twice, it is void.
            let event = Event::Returned {
                reading: reading.clone(),
                sitting: String::new(),
                calls: Vec::new(),
                passages: Vec::new(),
            };
            open.add(root, event)?;
            log.add(What::Voided { reading })?;
        }
    }
    Ok(())
}

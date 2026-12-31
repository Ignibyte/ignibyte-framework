//! Whether a page came back whole to the agent that asked for it, by what the hooks
//! of its client told and by nothing the agent says of itself.
//!
//! The two clients tell different things. Claude Code tells what its model is given
//! of each call, once an answer's calls are over: that must be the page, byte for
//! byte. Codex tells what a call gave before it cuts it, and when a model is asked
//! and has answered. So a hook hands the page over itself, with a challenge in its
//! middle, and the challenge must be named in the answer to the first request after
//! it.

use crate::knowledge::log::Act;
use crate::knowledge::log::Agent;
use crate::knowledge::log::Call;
use crate::knowledge::log::Client;
use crate::knowledge::log::Delivery;
use crate::knowledge::log::Entry;
use crate::knowledge::log::Printed;
use crate::knowledge::log::Request;
use crate::knowledge::log::What;
use crate::knowledge::log::Who;

/// What a request of a model is that an agent's answer comes from.
const SAMPLING: &str = "sampling";

/// What the kind of one that cuts a context holds.
const COMPACTION: &str = "compaction";

/// What the ids of calls made within another call begin with.
const NESTED: [&str; 2] = ["toolu_cc_", "repl_"];

/// The tool of a shell.
const SHELL: &str = "Bash";

/// How a call stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum State {
    /// It is not over, or not all of it is told.
    Open,
    /// It was made once and is over, by an agent that is known; the place of its last
    /// report.
    Done(usize),
    /// It shows nothing.
    Void,
}

/// A page that came back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Receipt {
    /// What was printed.
    pub(super) printed: Printed,
    /// The digest of what named it.
    pub(super) name: String,
    /// Whose it is.
    pub(super) who: Who,
    /// The ids of the call that read it and of the one that named it.
    pub(super) calls: [String; 2],
}

/// An answer of a model that is over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Answer {
    /// The id of the request it answers.
    pub(super) request: String,
    /// Which attempt of it.
    pub(super) attempt: u64,
    /// Its own id.
    pub(super) response: String,
    /// Where its end was told.
    ended: usize,
}

/// The answer a call is in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Look {
    /// It is the answer to the first request after each page it names, whole.
    Answer(Answer),
    /// It has not ended yet.
    Wait,
    /// It shows nothing.
    Void,
}

/// The call that begins at `at`.
fn begun(log: &[Entry], at: usize) -> Option<(&Call, &Act, &[String])> {
    match &log.get(at)?.what {
        What::Before { call, act, names } => Some((call, act, names)),
        _ => None,
    }
}

/// The places of the entries that `is` holds of.
fn places<'log>(
    log: &'log [Entry],
    is: impl Fn(&What) -> bool + 'log,
) -> impl Iterator<Item = usize> + 'log {
    log.iter()
        .enumerate()
        .filter(move |(_, entry)| is(&entry.what))
        .map(|(at, _)| at)
}

/// Whether `what` cuts what an agent of `session` knows.
pub(super) fn cuts(what: &What, session: &str) -> bool {
    match what {
        // An event that names no session may be of any.
        What::Ended { session: of, .. } => of.as_ref().is_none_or(|of| of == session),
        What::Asked { request } => {
            let kind = request.kind.as_deref().unwrap_or_default();
            let who = request.who.as_ref();
            kind.contains(COMPACTION) && who.is_none_or(|who| who.session == session)
        }
        What::Unread => true,
        _ => false,
    }
}

/// Whether `what` stops what an agent of `session` was doing.
fn stops(what: &What, session: &str) -> bool {
    match what {
        What::Interrupted { session: of } => of.as_ref().is_none_or(|of| of == session),
        What::Ended {
            session: of,
            is_new: true,
        } => of.as_ref().is_none_or(|of| of == session),
        What::Unread => true,
        _ => false,
    }
}

/// Whether what `session` knows was cut, or its answer stopped, between two places.
fn is_cut(log: &[Entry], session: &str, from: usize, to: usize) -> bool {
    let between = log.iter().take(to).skip(from.saturating_add(1));
    between
        .map(|entry| &entry.what)
        .any(|what| cuts(what, session) || stops(what, session))
}

/// The sitting `who` is in at `at`: one agent of one session, since what it knows was
/// last cut.
pub(super) fn sitting(log: &[Entry], at: usize, who: &Who) -> String {
    let before = log.iter().take(at.saturating_add(1)).rev();
    let mut cut = before.filter(|entry| cuts(&entry.what, &who.session));
    let since = cut.next().map_or("", |entry| entry.at.as_str());
    let agent = match &who.agent {
        Agent::Main => "main",
        Agent::Child(id, _) => id,
        Agent::Unclear => "",
    };
    rustal_wf::digest(&format!("{} {agent} {since}", who.session))
}

/// How the call that begins at `at` stands.
pub(super) fn state(log: &[Entry], at: usize) -> State {
    let Some((call, ..)) = begun(log, at) else {
        return State::Void;
    };
    let (Some(who), Some(id), true) = (&call.who, &call.id, call.is_whole()) else {
        return State::Void;
    };
    let same = |other: &Call| other.id.as_ref() == Some(id);
    let is_before = |what: &What| matches!(what, What::Before { call, .. } if same(call));
    let is_closed =
        |what: &What| matches!(what, What::Closed { id: other } if other.as_ref() == Some(id));
    if places(log, is_before).count() != 1
        || places(log, is_closed).next().is_some()
        || NESTED.iter().any(|mark| id.starts_with(mark))
    {
        return State::Void;
    }
    let ended = log.len();
    let dead = places(log, |what| stops(what, &who.session))
        .find(|stop| *stop > at)
        .unwrap_or(ended);
    let after: Vec<usize> = places(
        log,
        |what| matches!(what, What::After { call, .. } if same(call)),
    )
    .collect();
    let open = if dead < ended {
        State::Void
    } else {
        State::Open
    };
    let after = match after.as_slice() {
        [] => return open,
        [one] => *one,
        _ => return State::Void,
    };
    let is_own = log.get(after).is_some_and(
        |entry| matches!(&entry.what, What::After { call: other, .. } if other == call),
    );
    if after < at || !is_own {
        return State::Void;
    }
    match call.client {
        Client::Codex => {
            if is_of_thread(log, call, who) {
                State::Done(after)
            } else {
                State::Void
            }
        }
        Client::Claude => match batched(log, call, id) {
            Batched::None => open,
            Batched::Once(batch) if batch > after && is_alone(log, at, batch, who) => {
                State::Done(batch)
            }
            Batched::Once(..) | Batched::Unclear => State::Void,
        },
    }
}

/// Where a batch tells of a call.
#[derive(Clone, Copy, Debug)]
enum Batched {
    /// Nowhere yet.
    None,
    /// Once, as it was made: the place.
    Once(usize),
    /// More than once, or as another.
    Unclear,
}

/// Where a batch tells of `call`, whose id is `id`.
fn batched(log: &[Entry], call: &Call, id: &str) -> Batched {
    let mut out = Batched::None;
    let entries = log.iter().enumerate();
    for (at, entry) in entries {
        let What::Batch { calls } = &entry.what else {
            continue;
        };
        for one in calls {
            if one.call.id.as_deref() != Some(id) {
                continue;
            }
            if matches!(out, Batched::None) && one.call == *call {
                out = Batched::Once(at);
            } else {
                return Batched::Unclear;
            }
        }
    }
    out
}

/// Whether, from `from` to `to`, the agent `who` of Claude Code is told from any other: a
/// child that began once and runs with no other, or the main one while no child does.
fn is_alone(log: &[Entry], from: usize, to: usize, who: &Who) -> bool {
    let mut running: Vec<&Who> = Vec::new();
    let is_told = |running: &[&Who]| match running {
        [] => who.agent == Agent::Main,
        [one] => who.agent != Agent::Main && *one == who,
        _ => false,
    };
    let entries = log.iter().enumerate().take(to.saturating_add(1));
    for (at, entry) in entries {
        match &entry.what {
            What::Started { who: Some(one) } if one.session == who.session => running.push(one),
            What::Stopped { who: Some(one) } if one.session == who.session => {
                if let Some(place) = running.iter().position(|other| *other == one) {
                    running.swap_remove(place);
                }
            }
            What::Started { who: None } => return false,
            What::Ended {
                session,
                is_new: true,
            } if session.as_ref() == Some(&who.session) => running.clear(),
            _ => {}
        }
        if at >= from && !is_told(&running) {
            return false;
        }
    }
    true
}

/// The thread of `who`: a child's is its id, and the main agent's its session.
fn thread(who: &Who) -> Option<&String> {
    match &who.agent {
        Agent::Main => Some(&who.session),
        Agent::Child(id, _) => Some(id),
        Agent::Unclear => None,
    }
}

/// Whether each request of the turn `call` is of is of the thread of `who`.
fn is_of_thread(log: &[Entry], call: &Call, who: &Who) -> bool {
    let mut any = false;
    for entry in log {
        let What::Asked { request } = &entry.what else {
            continue;
        };
        let session = request.who.as_ref().map(|other| &other.session);
        if session == Some(&who.session) && request.turn == call.turn {
            any = true;
            if request.who.as_ref() != Some(who) || request.thread.as_ref() != thread(who) {
                return false;
            }
        }
    }
    any
}

/// The answer the call at `at` of Codex is in, which names pages that were handed to
/// its agent.
pub(super) fn look(log: &[Entry], at: usize) -> Look {
    let Some((call, Act::Took, names)) = begun(log, at) else {
        return Look::Void;
    };
    let Some(who) = call.who.as_ref().filter(|_| call.is_whole()) else {
        return Look::Void;
    };
    let mut answer: Option<Answer> = None;
    let mut waits = false;
    let numbered = names.iter().enumerate();
    for (nth, name) in numbered {
        let twice = names.iter().take(nth).any(|other| other == name);
        let Some((read, after)) = handed(log, name).filter(|_| !twice) else {
            return Look::Void;
        };
        let is_own = begun(log, read)
            .is_some_and(|(call, act, _)| *act == Act::Read && call.who.as_ref() == Some(who));
        if !is_own
            || state(log, read) != State::Done(after)
            || after >= at
            || is_named_elsewhere(log, name, at)
            || is_cut(log, &who.session, read, at)
            || is_between(log, &who.session, after, at)
            || is_shell_open(log, &who.session, at)
        {
            return Look::Void;
        }
        match requested(log, who, call, after, at) {
            Look::Void => return Look::Void,
            Look::Wait => waits = true,
            Look::Answer(one) => {
                if answer.as_ref().is_some_and(|other| *other != one) {
                    return Look::Void;
                }
                answer = Some(one);
            }
        }
    }
    match answer {
        _ if waits => Look::Wait,
        Some(answer) => Look::Answer(answer),
        None => Look::Void,
    }
}

/// The delivery at `entry`, if one is there.
fn delivery(entry: &Entry) -> Option<&Delivery> {
    match &entry.what {
        What::After { delivery, .. } => delivery.as_ref(),
        _ => None,
    }
}

/// Where the call that read the page `name` names begins, and where the page was
/// handed over; none when it was not, or more than once, or stood in what a tool
/// gave.
fn handed(log: &[Entry], name: &String) -> Option<(usize, usize)> {
    let is_loose =
        |entry: &Entry| matches!(&entry.what, What::After { holds, .. } if holds.contains(name));
    if log.iter().any(is_loose) {
        return None;
    }
    let mut own = log
        .iter()
        .enumerate()
        .filter(|(_, entry)| delivery(entry).is_some_and(|one| one.challenge == *name));
    let ((after, entry), None) = (own.next()?, own.next()) else {
        return None;
    };
    let reading = &delivery(entry)?.reading;
    let again = log.iter().filter_map(delivery);
    if again.filter(|one| one.reading == *reading).count() != 1 {
        return None;
    }
    let What::After { call, .. } = &entry.what else {
        return None;
    };
    let read = places(
        log,
        |what| matches!(what, What::Before { call: other, .. } if other.id == call.id),
    )
    .next()?;
    Some((read, after))
}

/// Whether another call than the one at `at` has `name` in what it runs.
fn is_named_elsewhere(log: &[Entry], name: &String, at: usize) -> bool {
    log.iter().enumerate().any(|(place, entry)| {
        place != at && matches!(&entry.what, What::Before { names, .. } if names.contains(name))
    })
}

/// Whether the session made another call than a reading, a naming or one of its
/// agents between two places.
fn is_between(log: &[Entry], session: &str, from: usize, to: usize) -> bool {
    let is_of = |call: &Call| call.who.as_ref().is_none_or(|who| who.session == session);
    let mut between = log.iter().take(to).skip(from.saturating_add(1));
    between.any(|entry| match &entry.what {
        What::Before { call, act, .. } => {
            is_of(call) && !matches!(act, Act::Read | Act::Took | Act::Agents)
        }
        What::After { call, .. } => {
            let mut began = log.iter().filter_map(|entry| match &entry.what {
                What::Before {
                    call: other, act, ..
                } if other.id == call.id => Some(act),
                _ => None,
            });
            let is_plain = began
                .next()
                .is_some_and(|act| matches!(act, Act::Read | Act::Took | Act::Agents));
            is_of(call) && !is_plain
        }
        _ => false,
    })
}

/// Whether a command of the session's shell, other than a reading, still ran at
/// `to`: it may have been given the page.
fn is_shell_open(log: &[Entry], session: &str, to: usize) -> bool {
    let mut open: Vec<&Option<String>> = Vec::new();
    let entries = log.iter().take(to);
    for entry in entries {
        match &entry.what {
            What::Before { call, act, .. } => {
                let is_of = call.who.as_ref().is_none_or(|who| who.session == session);
                let is_shell = call.tool.as_deref().is_none_or(|tool| tool == SHELL);
                if is_of && is_shell && !matches!(act, Act::Read | Act::Took) {
                    open.push(&call.id);
                }
            }
            What::After { call, .. } => open.retain(|id| **id != call.id || id.is_none()),
            What::Closed { id } => open.retain(|other| *other != id || id.is_none()),
            What::Ended {
                session: of,
                is_new: true,
            } if of.as_deref() == Some(session) => open.clear(),
            _ => {}
        }
    }
    !open.is_empty()
}

/// The answer to the first request of `who` after `after` that was not broken off,
/// if `call`, which begins at `at`, is in it.
fn requested(log: &[Entry], who: &Who, call: &Call, after: usize, at: usize) -> Look {
    let asked = |place: usize| match log.get(place).map(|entry| &entry.what) {
        Some(What::Asked { request }) => Some(request),
        _ => None,
    };
    let is_own = |request: &Request| request.who.as_ref() == Some(who);
    let starts: Vec<usize> = places(log, |what| matches!(what, What::Asked { .. })).collect();
    let is_followed = |from: usize| {
        starts
            .iter()
            .any(|place| from < *place && *place < at && asked(*place).is_some_and(is_own))
    };
    let later = starts.iter().copied().filter(|start| *start > after);
    for start in later {
        let Some(request) = asked(start) else {
            continue;
        };
        if let Some(other) = &request.who {
            if other.session != who.session {
                continue;
            }
            let is_clear = request.thread.is_some() && request.thread.as_ref() == thread(other);
            if other != who && is_clear {
                continue;
            }
        }
        if request.kind.as_deref() != Some(SAMPLING) {
            continue;
        }
        if start > at {
            return Look::Void;
        }
        let is_whole = is_own(request)
            && request.turn.is_some()
            && request.id.is_some()
            && request.attempt.is_some_and(|attempt| attempt >= 1)
            && request.thread.as_ref() == thread(who);
        let again = starts.iter().filter_map(|place| asked(*place));
        let again = again.filter(|other| is_attempt(other, request)).count();
        let ends: Vec<(usize, &Entry)> = log
            .iter()
            .enumerate()
            .filter(|(_, entry)| {
                matches!(&entry.what, What::Answered { request: other, .. } if is_attempt(other, request))
            })
            .collect();
        if !is_whole || again != 1 {
            return Look::Void;
        }
        let (end, entry) = match ends.as_slice() {
            [] if is_followed(start) => return Look::Void,
            [] => return Look::Wait,
            [one] => *one,
            _ => return Look::Void,
        };
        let What::Answered {
            request: other,
            status,
            response,
        } = &entry.what
        else {
            return Look::Void;
        };
        if end <= start || other != request {
            return Look::Void;
        }
        match (status.as_deref(), response) {
            (Some("failed" | "cancelled"), _) if is_followed(start) => {}
            (Some("completed"), Some(response))
                if !is_followed(start)
                    && request.turn == call.turn
                    && is_one_response(log, response) =>
            {
                let (Some(request), Some(attempt)) = (&request.id, request.attempt) else {
                    return Look::Void;
                };
                return Look::Answer(Answer {
                    request: request.clone(),
                    attempt,
                    response: response.clone(),
                    ended: end,
                });
            }
            _ => return Look::Void,
        }
    }
    Look::Void
}

/// Whether `one` and `other` are the same attempt of the same request.
fn is_attempt(one: &Request, other: &Request) -> bool {
    one.id == other.id && one.attempt == other.attempt
}

/// Whether one request alone ended with the answer `response`.
fn is_one_response(log: &[Entry], response: &String) -> bool {
    let is_it =
        |what: &What| matches!(what, What::Answered { response: Some(one), .. } if one == response);
    places(log, is_it).count() == 1
}

/// The pages that the call at `at`, which names them, shows to have come back; none
/// when one of them did not.
pub(super) fn receipts(log: &[Entry], at: usize) -> Vec<Receipt> {
    let Some((call, Act::Took, names)) = begun(log, at) else {
        return Vec::new();
    };
    let (Some(who), Some(id), State::Done(done)) = (&call.who, &call.id, state(log, at)) else {
        return Vec::new();
    };
    if is_cut(log, &who.session, at, done) {
        return Vec::new();
    }
    if call.client == Client::Codex {
        let Look::Answer(answer) = look(log, at) else {
            return Vec::new();
        };
        if !is_admitted(log, id, &answer, at, done) {
            return Vec::new();
        }
    }
    let mut out = Vec::new();
    let numbered = names.iter().enumerate();
    for (nth, name) in numbered {
        let is_again = names.iter().take(nth).any(|other| other == name);
        let one = match call.client {
            Client::Codex => delivered(log, name),
            Client::Claude => reported(log, name, who, at, done),
        };
        let Some((printed, read)) = one.filter(|_| !is_again) else {
            return Vec::new();
        };
        out.push(Receipt {
            printed,
            name: name.clone(),
            who: who.clone(),
            calls: [read, id.clone()],
        });
    }
    out
}

/// Whether the call `id`, which begins at `at` and is over at `done`, was let through
/// once, for the answer `answer`, when that had ended.
fn is_admitted(log: &[Entry], id: &String, answer: &Answer, at: usize, done: usize) -> bool {
    let is_of = |what: &What| matches!(what, What::Admitted { id: other, .. } if other == id);
    let mut admitted = places(log, is_of);
    let (Some(place), None) = (admitted.next(), admitted.next()) else {
        return false;
    };
    let Some(What::Admitted {
        request,
        attempt,
        response,
        ..
    }) = log.get(place).map(|entry| &entry.what)
    else {
        return false;
    };
    *request == answer.request
        && *attempt == answer.attempt
        && *response == answer.response
        && at < place
        && answer.ended < place
        && place < done
}

/// The page `name` names, which was handed over, and the call that read it.
fn delivered(log: &[Entry], name: &String) -> Option<(Printed, String)> {
    let (read, after) = handed(log, name)?;
    let reading = &delivery(log.get(after)?)?.reading;
    let mut printed = log.iter().filter_map(|entry| match &entry.what {
        What::Printed(one) if one.reading == *reading => Some(one),
        _ => None,
    });
    let (Some(printed), None) = (printed.next(), printed.next()) else {
        return None;
    };
    Some((printed.clone(), begun(log, read)?.0.id.clone()?))
}

/// The page whose token `name` is, when what Claude Code gave the model of the one
/// call that read it is all that was printed, and the call at `at` alone names it
/// after that and is over at `done`, with no other agent beside; with the call that read
/// it.
fn reported(
    log: &[Entry],
    name: &String,
    who: &Who,
    at: usize,
    done: usize,
) -> Option<(Printed, String)> {
    let mut printed = log.iter().enumerate().filter_map(|(place, entry)| {
        let What::Printed(one) = &entry.what else {
            return None;
        };
        (one.token == *name).then_some((place, one))
    });
    let (Some((place, printed)), None) = (printed.next(), printed.next()) else {
        return None;
    };
    let mut given = log.iter().flat_map(|entry| match &entry.what {
        What::Batch { calls } => calls.as_slice(),
        _ => &[],
    });
    let is_it =
        |one: &&crate::knowledge::log::Reported| one.output.as_ref() == Some(&printed.frame);
    let (Some(one), None) = (given.by_ref().find(is_it), given.find(is_it)) else {
        return None;
    };
    let id = one.call.id.as_ref()?;
    let read = places(
        log,
        |what| matches!(what, What::Before { call, .. } if call.id.as_ref() == Some(id)),
    )
    .next()?;
    let (call, act, _) = begun(log, read)?;
    let State::Done(batch) = state(log, read) else {
        return None;
    };
    let holds = *act == Act::Read
        && call.who.as_ref() == Some(who)
        && read < place
        && place < batch
        && batch < at
        && !is_named_elsewhere(log, name, at)
        && !is_cut(log, &who.session, read, at)
        && is_alone(log, read, done, who);
    holds.then(|| (printed.clone(), id.clone()))
}

//! When a page counts as come back, by the events the hooks of a client told. One
//! fault is planted at a time in a reading that is right otherwise.

use std::path::Path;

use serde_json::Value;
use serde_json::json;

use crate::client::CODEX;
use crate::client::Client;
use crate::client::Kind;
use crate::knowledge;
use crate::support;
use crate::wall;

/// What the hooks told, in order.
const HEARD: &str = "target/ignibyte/heard.jsonl";

/// The page that is read: one passage.
const READ: &str = "ignibyte wf read entity:Locker/deposit";

/// Holds the record of the run in `app` to `wanted` pages that came back.
fn returned(app: &Path, name: &str, wanted: usize) -> Result<(), String> {
    let events = knowledge::events(app)?;
    let found = events.iter().filter(|event| *event == "returned").count();
    if found == wanted {
        Ok(())
    } else {
        Err(format!(
            "{name}: {wanted} pages came back, and the record has {found}: {events:?}"
        ))
    }
}

/// What another child of the session does at one moment of a reading.
type Other = fn(&Client, &str) -> Result<(), String>;

/// Begins the other child at `from` and ends it at `to`, when it is that moment.
fn runs(client: &Client, now: &str, from: &str, to: &str) -> Result<(), String> {
    let mut other = client.clone();
    other.agent = Some("other".to_owned());
    if now == from {
        other.tell("SubagentStart", json!({}))?;
    }
    if now == to {
        other.tell("SubagentStop", json!({}))?;
    }
    Ok(())
}

#[test]
fn a_page_comes_back_to_a_child_that_runs_alone() -> Result<(), String> {
    let cases: [(&str, Other, usize); 7] = [
        ("alone", |_, _| Ok(()), 1),
        ("before", |one, now| runs(one, now, "began", "read"), 1),
        ("throughout", |one, now| runs(one, now, "began", "end"), 0),
        (
            "at-the-start",
            |one, now| runs(one, now, "began", "reading"),
            0,
        ),
        ("between", |one, now| runs(one, now, "reported", "name"), 0),
        (
            "at-the-name",
            |one, now| runs(one, now, "naming", "named"),
            0,
        ),
        ("after", |one, now| runs(one, now, "end", "end"), 1),
    ];
    for (name, other, wanted) in cases {
        let app = knowledge::locker(&format!("receipt-{name}"))?;
        let mut child = Client::new(&app, Kind::Claude, "s").child("editor")?;
        other(&child, "began")?;
        other(&child, "read")?;
        let read = child.shell(READ);
        child.before(&read)?;
        other(&child, "reading")?;
        let printed = crate::client::run(&app, READ)?;
        child.after(&read, &printed)?;
        child.batch(&[(read, printed.clone())])?;
        other(&child, "reported")?;
        other(&child, "name")?;
        let command = format!("ignibyte wf read --took {}", child.named(&printed, "")?);
        let name_it = child.shell(&command);
        child.before(&name_it)?;
        let noted = crate::client::run(&app, &command)?;
        other(&child, "naming")?;
        child.after(&name_it, &noted)?;
        other(&child, "named")?;
        child.batch(&[(name_it, noted)])?;
        other(&child, "end")?;
        returned(&app, name, wanted)?;
    }
    Ok(())
}

/// A change of what was heard between the admission of a call and its end.
type Change = fn(&mut Vec<Value>) -> Result<(), String>;

/// The place of the last entry of `heard` that tells `what`.
fn last(heard: &[Value], what: &str) -> Result<usize, String> {
    let found = heard
        .iter()
        .rposition(|entry| entry.get("what").and_then(Value::as_str) == Some(what));
    found.ok_or_else(|| format!("nothing heard is `{what}`"))
}

/// Puts `value` at `path` in the last entry that tells `what`.
fn set(heard: &mut [Value], what: &str, path: &str, value: Value) -> Result<(), String> {
    let at = last(heard, what)?;
    let place = heard.get_mut(at).and_then(|entry| entry.pointer_mut(path));
    *place.ok_or_else(|| format!("`{what}` has no `{path}`"))? = value;
    Ok(())
}

#[test]
fn a_page_comes_back_to_codex_by_one_admission_of_one_answer() -> Result<(), String> {
    let cases: [(&str, Change, usize); 8] = [
        ("whole", |_| Ok(()), 1),
        (
            "response",
            |heard| set(heard, "admitted", "/response", json!("another")),
            0,
        ),
        (
            "call",
            |heard| set(heard, "admitted", "/id", json!("another")),
            0,
        ),
        (
            "request",
            |heard| {
                set(heard, "asked", "/request/id", json!("another"))?;
                set(heard, "answered", "/request/id", json!("another"))
            },
            0,
        ),
        (
            "attempt",
            |heard| {
                set(heard, "asked", "/request/attempt", json!(2))?;
                set(heard, "answered", "/request/attempt", json!(2))
            },
            0,
        ),
        (
            "order",
            |heard| {
                let answered = heard.remove(last(heard, "answered")?);
                heard.push(answered);
                Ok(())
            },
            0,
        ),
        (
            "none",
            |heard| {
                heard.remove(last(heard, "admitted")?);
                Ok(())
            },
            0,
        ),
        (
            "two",
            |heard| {
                let admitted = heard.get(last(heard, "admitted")?).cloned();
                heard.extend(admitted);
                Ok(())
            },
            0,
        ),
    ];
    let each = CODEX
        .iter()
        .flat_map(|kind| cases.iter().map(move |case| (*kind, case)));
    for (kind, (name, change, wanted)) in each {
        let app = knowledge::locker(&format!("receipt-{kind:?}-{name}"))?;
        let mut client = Client::new(&app, kind, "s");
        let (printed, handed) = client.bash(READ)?;
        let command = format!(
            "ignibyte wf read --took {}",
            client.named(&printed, &handed)?
        );
        client.asked()?;
        let call = client.shell(&command);
        let admitted = client.before(&call)?;
        if admitted.code != Some(0) {
            return Err(format!(
                "{name}: the call is right as it is made: {admitted:?}"
            ));
        }
        let mut heard = Vec::new();
        let kept = wall::text(&app, HEARD)?;
        let lines = kept.lines();
        for line in lines {
            heard.push(serde_json::from_str(line).map_err(|error| format!("{line}: {error}"))?);
        }
        change(&mut heard)?;
        let lines: Vec<String> = heard.iter().map(|entry| format!("{entry}\n")).collect();
        wall::put(&app, HEARD, &lines.concat())?;
        let noted = crate::client::run(&app, &command)?;
        client.after(&call, &noted)?;
        returned(&app, name, *wanted)?;
    }
    Ok(())
}

#[test]
fn an_answer_may_end_while_the_hook_of_its_call_waits() -> Result<(), String> {
    for kind in CODEX {
        let app = knowledge::locker(&format!("receipt-{kind:?}-streamed"))?;
        let mut client = Client::new(&app, kind, "s");
        let (printed, handed) = client.bash(READ)?;
        let command = format!(
            "ignibyte wf read --took {}",
            client.named(&printed, &handed)?
        );
        client.asks()?;
        let call = client.shell(&command);
        let mut ending = client.clone();
        let admitted = std::thread::scope(|scope| {
            let waiting = scope.spawn(|| client.before(&call));
            std::thread::sleep(std::time::Duration::from_millis(600));
            let ended = ending.answered("completed");
            let admitted = waiting
                .join()
                .map_err(|_| "the hook of the call fell".to_owned())?;
            ended.and(admitted)
        })?;
        if admitted.code != Some(0) {
            return Err(format!(
                "the call is let through at its answer's end: {admitted:?}"
            ));
        }
        let noted = crate::client::run(&app, &command)?;
        client.after(&call, &noted)?;
        returned(&app, "streamed", 1)?;
    }
    Ok(())
}

/// Runs `ignibyte wf read` of `address` in `app`, and holds it to exit `code`, to
/// saying `says`, and to a record that is written only when it reads.
fn reads(app: &Path, address: &str, code: i32, says: &str) -> Result<(), String> {
    let before = wall::text(app, crate::workflow::RECORD)?;
    let run = support::run(app, &["wf", "read", address])?;
    let is_kept = wall::text(app, crate::workflow::RECORD)? != before;
    let said = format!("{}{}", run.stdout, run.stderr);
    if run.code == Some(code) && said.contains(says) && is_kept == (code == 0) {
        Ok(())
    } else {
        Err(format!(
            "`wf read {address}` must exit {code} and say {says:?}; it exited {:?}, its record \
             changed: {is_kept}: {said}",
            run.code
        ))
    }
}

/// What a reading says of what it cannot tell.
const UNKNOWN: &str = "it is not known whether the app has";

#[test]
fn a_source_that_does_not_read_is_unknown_and_never_absent() -> Result<(), String> {
    let app = knowledge::locker("receipt-unknown")?;
    reads(&app, "role:helper", 0, "absent role:helper")?;
    reads(
        &app,
        "capability:let-locker",
        0,
        "absent capability:let-locker",
    )?;
    reads(&app, "entity:Locker/guard:1", 1, "has no guard 1")?;

    // A spec that says no name may be of any thing of its kind.
    let role = "roles/helper.role.toml";
    for broken in ["about = \"Helps.\"\n", "name = 3\n", "name = \"helper\n"] {
        wall::put(&app, role, broken)?;
        reads(&app, "role:helper", 1, UNKNOWN)?;
        reads(&app, "role:clerk", 1, UNKNOWN)?;
    }
    wall::put(&app, role, "name = \"helper\"\nabout = \"Helps.\"\n")?;
    reads(&app, "role:helper", 0, "about = \"Helps.\"")?;

    // What the run drafts itself is no source, and must read all the same.
    let draft = "product/capabilities/let-locker.toml";
    let whole = "name = \"let-locker\"\nabout = \"Let one.\"\nactor = \"clerk\"\nuses = [\"entity:Locker\"]\n\n[[scenario]]\nid = \"let-locker\"\nkind = \"primary\"\nstarts = \"/lockers\"\nsteps = [\"let A1\"]\noutcome = \"A1 is let\"\n";
    wall::put(&app, draft, "name = \"let-locker\nabout = ")?;
    reads(&app, "capability:let-locker", 1, UNKNOWN)?;
    wall::put(&app, draft, whole)?;
    reads(
        &app,
        "capability:let-locker/let-locker",
        0,
        "absent capability:let-locker",
    )?;

    // A guard the change adds is known to have been none, and one it takes away to
    // have been there; of a file that does not read, neither is.
    let entity = "entities/locker.entity.toml";
    let was = wall::text(&app, entity)?;
    let guard = "\n[[guard]]\non = [\"delete\"]\nfield = \"state\"\nis = [\"let\"]\nsays = \"It is let.\"\n";
    wall::put(&app, entity, &format!("{was}{guard}"))?;
    reads(&app, "entity:Locker/guard:1", 0, "It is let.")?;
    wall::put(&app, entity, &format!("{was}[[guard]\n"))?;
    reads(&app, "entity:Locker/guard:1", 1, UNKNOWN)?;
    reads(&app, "entity:Locker/deposit", 1, UNKNOWN)
}

#[test]
fn a_guard_that_was_there_is_shown_as_it_was() -> Result<(), String> {
    let guard = "\n[[guard]]\non = [\"delete\"]\nfield = \"state\"\nis = [\"let\"]\nsays = \"It is let.\"\n";
    let app = knowledge::locker("receipt-guard")?;
    support::done(&app, &["wf", "abandon", "--because", "a guard first"])?;
    let entity = "entities/locker.entity.toml";
    let was = wall::text(&app, entity)?;
    wall::put(&app, entity, &format!("{was}{guard}"))?;
    support::done(&app, &["regenerate"])?;
    crate::wall::save(&app, "a guard")?;
    support::done(&app, &["wf", "start", crate::workflow::NAME])?;
    wall::put(&app, entity, &was)?;
    reads(&app, "entity:Locker/guard:1", 0, "It is let.")?;
    wall::put(&app, entity, &format!("{was}[[guard]\n"))?;
    reads(&app, "entity:Locker/guard:1", 1, UNKNOWN)
}

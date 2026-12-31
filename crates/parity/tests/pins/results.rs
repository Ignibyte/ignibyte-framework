//! `ignibyte-parity results`: what a run kept is read whole, cut short or not at all, and
//! nothing private is ever kept of what a command said.

use std::collections::BTreeMap;
use std::path::Path;

use ignibyte_parity::plain::Names;
use ignibyte_parity::results;
use ignibyte_parity::results::Control;
use ignibyte_parity::results::Results;
use ignibyte_parity::results::Round;
use ignibyte_parity::results::Verdict;
use ignibyte_parity::trial::effects::State;
use ignibyte_parity::trial::effects::Told;
use ignibyte_parity::trial::scan;
use ignibyte_parity::trial::snapshot::Raw;

use crate::kept;
use crate::kept::CASES;
use crate::kept::Made;
use crate::support;

/// What is done to a run before it is written.
type Change = fn(&mut Made) -> Result<(), String>;

/// What is done to a control.
type Spoiled = fn(&mut Made, &mut Control) -> Result<(), String>;

/// A random name, as an app makes one.
const TOKEN: &str = "3f2b8c1d9e7a4b5c8d6e0f1a2b3c4d5e";

/// The tag a scenario puts in a name.
const TAG: &str = "a1b2c3d4e5f6";

/// Runs `results` on `folder`.
fn results(folder: &Path) -> Result<support::Answer, String> {
    support::parity(
        Path::new(support::CRATE),
        &["results".as_ref(), folder.as_ref()],
    )
}

/// Holds what `made` is told as to the committed file `name`, and its exit to `code`.
fn told(root: &Path, name: &str, made: &Made, code: i32) -> Result<(), String> {
    let answer = results(&made.put(root, name)?)?;
    if answer.code != Some(code) {
        return Err(format!("`{name}` must be exit {code}, and was {answer:?}"));
    }
    let path = format!("planted/results/{name}.txt");
    support::held(&Path::new(support::CRATE).join(path), &answer.said)
}

#[test]
fn a_run_is_told_as_whole_failed_or_cut_short() -> Result<(), String> {
    let root = support::scratch("results-told")?;
    let whole = Made::new()?;
    told(&root, "whole", &whole, 0)?;
    let mut failed = whole.clone();
    kept::fail(failed.case(1)?, "Expected: \"sent\"\nReceived: \"lost\"");
    told(&root, "failed", &failed, 1)?;
    told(&root, "control", &Made::control()?, 1)?;
    // Every case ended, and the run did not say so.
    let mut unended = whole.clone();
    unended.fault = Some("the runner says nothing any more".to_owned());
    told(&root, "unended", &unended, 1)?;
    // A kill in the middle of a line: what is before it counts, and what it began does not.
    let folder = whole.put(&root, "partial")?;
    let run = folder.join(results::RUN);
    let text = support::text(&run)?;
    let at = text
        .rfind("{\"what\":\"case\"")
        .ok_or("the run has no case")?;
    support::put(&run, text.get(..at + 30).unwrap_or_default())?;
    let answer = results(&folder)?;
    let last = "shared send/the-last.spec.ts: not-run: cut short in `it is on its way`";
    if answer.code != Some(1) || !answer.said.contains(last) {
        return Err(format!("a cut line must leave `{last}`; it was {answer:?}"));
    }
    Ok(())
}

#[test]
fn a_run_that_does_not_agree_with_itself_is_refused() -> Result<(), String> {
    let root = support::scratch("results-refused")?;
    let changes: [(&str, Change, &str); 7] = [
        (
            "a-round-twice",
            |made| {
                let again = Round {
                    name: "shared".to_owned(),
                    cases: vec!["send/another.spec.ts".to_owned()],
                };
                made.run.order.push(again);
                Ok(())
            },
            "its order has the round shared twice",
        ),
        (
            "another-format",
            |made| {
                made.run.format = "ignibyte.results/2".to_owned();
                Ok(())
            },
            "its format is `ignibyte.results/2`",
        ),
        (
            "second-with-no-first",
            |made| {
                made.run.attempt = 2;
                Ok(())
            },
            "a second attempt names the run before it",
        ),
        (
            "twice-in-order",
            |made| {
                let mut again = made.run.order.clone();
                for round in &mut again {
                    "again".clone_into(&mut round.name);
                }
                made.run.order.extend(again);
                Ok(())
            },
            "its order has send/a-parcel.spec.ts twice",
        ),
        (
            "a-result-twice",
            |made| {
                let again = made.case(1)?.clone();
                made.seen.insert(1, again);
                Ok(())
            },
            "send/no-address.spec.ts is not the next case",
        ),
        (
            "an-unknown-case",
            |made| {
                made.case(3)?.case = "send/another.spec.ts".to_owned();
                Ok(())
            },
            "send/another.spec.ts is not the next case",
        ),
        (
            "a-missing-case",
            |made| {
                made.seen.pop();
                Ok(())
            },
            "the round shared is not over",
        ),
    ];
    refused(&root, &changes)
}

/// Holds a whole run to be refused after each of `changes`, by its words.
fn refused(root: &Path, changes: &[(&str, Change, &str)]) -> Result<(), String> {
    for (name, change, says) in changes {
        let mut made = Made::new()?;
        change(&mut made)?;
        support::refused(name, &results(&made.put(root, name)?)?, says)?;
    }
    Ok(())
}

#[test]
fn a_case_whose_verdict_its_own_steps_deny_is_refused() -> Result<(), String> {
    let root = support::scratch("results-denied")?;
    let changes: [(&str, Change, &str); 7] = [
        (
            "a-pass-with-an-error",
            |made| {
                made.case(0)?.errors.push("it broke".to_owned());
                Ok(())
            },
            "it passed, and a step, an assertion or an error says no",
        ),
        (
            "a-pass-with-a-step-that-did-not-hold",
            |made| {
                for step in made.case(0)?.steps.iter_mut().take(1) {
                    step.held = false;
                }
                Ok(())
            },
            "it passed, and a step, an assertion or an error says no",
        ),
        (
            "a-pass-with-an-assertion-that-did-not-hold",
            |made| {
                for one in &mut made.case(0)?.assertions {
                    one.held = false;
                }
                Ok(())
            },
            "it passed, and a step, an assertion or an error says no",
        ),
        (
            "a-pass-with-no-outcome",
            |made| {
                made.case(0)?.steps.pop();
                Ok(())
            },
            "it passed, and a step, an assertion or an error says no",
        ),
        (
            "a-pass-that-failed",
            |made| {
                made.case(0)?.status = "failed".to_owned();
                Ok(())
            },
            "its verdict is pass, and its status failed",
        ),
        (
            "a-failure-with-no-word",
            |made| {
                kept::fail(made.case(0)?, "");
                made.case(0)?.errors.clear();
                Ok(())
            },
            "it failed, and says nothing of why",
        ),
        (
            "steps-in-another-order",
            |made| {
                made.case(0)?.steps.reverse();
                Ok(())
            },
            "its steps are not the model's",
        ),
    ];
    refused(&root, &changes)
}

#[test]
fn a_run_whose_files_were_changed_is_refused() -> Result<(), String> {
    let root = support::scratch("results-changed")?;
    // Each is a file of a whole run, the text there, and what is put in its place.
    let edits = [
        (
            "a-file-changed",
            "cases/send/a-parcel.json",
            "\"exit\": 0",
            "\"exit\": 1",
            "cases/send/a-parcel.json has other bytes",
        ),
        (
            "a-start-changed",
            "rounds/shared-before.json",
            "[]",
            "[1]",
            "rounds/shared-before.json has other bytes",
        ),
        (
            "a-way-out",
            results::RUN,
            "rounds/shared-before.json",
            "../whole/rounds/shared-before.json",
            "leads out of the run",
        ),
        (
            "a-step-in-another-order",
            results::RUN,
            "\"name\":\"a sender is there\"",
            "\"name\":\"send it\"",
            "send/a-parcel.spec.ts has other steps than began",
        ),
        (
            "an-unknown-field",
            results::RUN,
            "\"attempt\":1",
            "\"attempt\":1,\"passed\":4",
            "unknown field `passed`",
        ),
        (
            "a-count-that-is-wrong",
            results::RUN,
            "\"cases\":4}",
            "\"cases\":5}",
            "it says it ended, and not every case did",
        ),
        (
            "something-after-the-end",
            results::RUN,
            "\"cases\":4}\n",
            "\"cases\":4}\n{\"what\":\"fault\",\"said\":\"late\"}\n",
            "something is after its end",
        ),
        (
            "a-part-of-a-line-after-the-end",
            results::RUN,
            "\"cases\":4}\n",
            "\"cases\":4}\n{\"what\":",
            "something is after its end",
        ),
    ];
    for (name, file, was, is, says) in edits {
        let folder = Made::new()?.put(&root, name)?;
        let path = folder.join(file);
        let text = support::text(&path)?;
        if !text.contains(was) {
            return Err(format!("`{name}` finds no `{was}` in {file}"));
        }
        support::put(&path, &text.replacen(was, is, 1))?;
        support::refused(name, &results(&folder)?, says)?;
    }
    // The runner's own report is held to the cases, and not only to its digest.
    let folder = Made::new()?.put(&root, "a-report-that-says-otherwise")?;
    let path = folder.join("rounds/shared-runner.json");
    let run = folder.join(results::RUN);
    let was = support::text(&path)?;
    let is = was.replacen("\"passed\"", "\"failed\"", 1);
    support::put(&path, &is)?;
    let digest = |text: &str| ignibyte_parity::plain::declared(text.as_bytes());
    let text = support::text(&run)?.replace(&digest(&was), &digest(&is));
    support::put(&run, &text)?;
    let says = "the runner's own report of shared says otherwise";
    support::refused("a-report", &results(&folder)?, says)
}

#[test]
fn a_control_counts_only_when_it_shows_what_it_must() -> Result<(), String> {
    let root = support::scratch("results-control")?;
    let read = |made: &Made, name: &str| -> Result<Results, String> {
        Results::read(&made.put(&root, name)?).map_err(|error| error.to_string())
    };
    read(&Made::control()?, "sound")?.control()?;
    let nothing = "nothing was planted that a failure could tell";
    let spoiled: [(&str, Spoiled, &str); 8] = [
        (
            "nothing-was-there",
            |_, control| {
                control.was = String::new();
                Ok(())
            },
            nothing,
        ),
        (
            "nothing-is-told",
            |_, control| {
                control.told = String::new();
                Ok(())
            },
            nothing,
        ),
        (
            "nothing-was-changed",
            |_, control| {
                control.is = control.was.clone();
                Ok(())
            },
            nothing,
        ),
        (
            "it-was-there-before",
            |_, control| {
                control.told = "toHaveText".to_owned();
                Ok(())
            },
            nothing,
        ),
        (
            "it-failed-by-something-else",
            |made, _| {
                kept::fail(made.case(1)?, "the page did not open");
                Ok(())
            },
            "did not fail by what was planted",
        ),
        (
            "a-sound-case-failed",
            |made, _| {
                kept::fail(made.case(0)?, "Expected: \"lost\"");
                Ok(())
            },
            "did not pass as it is",
        ),
        (
            "nothing-was-cut-short",
            |made, _| {
                made.cut = None;
                made.fault = Some("the runner says nothing any more".to_owned());
                Ok(())
            },
            "its harness went wrong",
        ),
        (
            "another-was-to-be-stopped",
            |_, control| {
                control.stopped = "send/the-last.spec.ts".to_owned();
                Ok(())
            },
            "was not cut short in a step",
        ),
    ];
    for (name, spoil, says) in spoiled {
        let mut made = Made::control()?;
        let mut control = made.run.control.take().ok_or("it is a control")?;
        spoil(&mut made, &mut control)?;
        made.run.control = Some(control);
        match read(&made, name)?.control() {
            Err(fault) if fault.contains(says) => {}
            other => return Err(format!("`{name}` must say `{says}`, and was {other:?}")),
        }
    }
    let whole = read(&Made::new()?, "no-control")?;
    if whole.control().is_ok() || !whole.is_passed() {
        return Err("a run is no control, and this one passed".to_owned());
    }
    Ok(())
}

/// What a command that mailed an invitation and a warning says, as the preload tells it.
fn invited() -> Told {
    let logged = |rest: &str| format!("2026-10-24T12:00:01.000001Z {rest}\n");
    let link = format!(
        "http://127.0.0.1:41999/invited/7/{TOKEN}?expires=1792929600&signature={TOKEN}{TOKEN}"
    );
    let mail = format!(
        " INFO laravel::mail: Mail logged id=<1@localhost> from=Trial <trial@localhost> \
         to=\"ann-{TAG}@example.test\" cc=\"\" bcc=\"\" subject=\"Welcome\" attachments=0 \
         text=\"Hello \\\"Ann\\\"\\n{link}\""
    );
    let warned = format!(" WARN app: a link {link} was used");
    Told {
        words: vec![
            "members:invite".to_owned(),
            format!("ann-{TAG}@example.test"),
        ],
        input: 0,
        exit: Some(0),
        ms: 12.6,
        out: format!("invited ann-{TAG}@example.test\n"),
        err: format!("{}{}", logged(&mail), logged(&warned)),
    }
}

#[test]
fn what_a_command_said_is_kept_with_no_link_and_no_random_name() -> Result<(), String> {
    let mut names = Names::new(vec!["planted-password".to_owned()]);
    let told = invited();
    if format!("{told:?}").contains("invited") {
        return Err("a command's words are told by `Debug`".to_owned());
    }
    let mut unread = Vec::new();
    let ran = told.kept(&mut names, &mut unread);
    let text = serde_json::to_string(&ran).map_err(|error| error.to_string())?;
    let left = [TOKEN, TAG, "Hello", "/invited/", "used"];
    if let Some(one) = left.iter().find(|one| text.contains(**one)) {
        return Err(format!("`{one}` is kept: {text}"));
    }
    if let Some(what) = scan::found(&text, &[]) {
        return Err(format!("{what} is kept: {text}"));
    }
    let [mail] = ran.mails.as_slice() else {
        return Err(format!("one mail was sent: {text}"));
    };
    let to = serde_json::to_string(&mail.to).map_err(|error| error.to_string())?;
    if to != "\"ann-<name 1>@example.test\"" || ran.logged.len() != 1 || !unread.is_empty() {
        return Err(format!(
            "the mail and the warning are kept: {text}, {unread:?}"
        ));
    }
    // Another body is another digest, and another link of the same shape is not.
    let again = |body: &str, token: &str| {
        let mut other = invited();
        other.err = other.err.replace("Hello", body).replace(TOKEN, token);
        other
            .kept(&mut Names::new(Vec::new()), &mut Vec::new())
            .mails
    };
    let same = again("Hello", "7f2b8c1d9e7a4b5c8d6e0f1a2b3c4d5f");
    if same != ran.mails || again("Bye", TOKEN) == ran.mails {
        return Err("a mail is told apart by its words alone".to_owned());
    }
    // The words of an assertion that are what a command said are found out, spaced or not.
    let whole = format!("Expect \"{} {}\" toContain", told.out, told.err);
    if !told.is_in(&whole) || told.is_in("invited") {
        return Err("only the whole of what was said is it".to_owned());
    }
    Ok(())
}

#[test]
fn what_cannot_be_kept_is_told_by_name() -> Result<(), String> {
    let mut names = Names::new(vec!["planted-password".to_owned()]);
    let mut unread = Vec::new();
    let mut told = invited();
    told.words.push("planted-password".to_owned());
    // A mail with a field that is unknown is no mail that was read.
    told.err = told.err.replace("attachments=0", "attached=0");
    let ran = told.kept(&mut names, &mut unread);
    unread.sort();
    let expected = [
        "a command's mail: it holds a mail that cannot be read",
        "a command's words: it holds a private value of the set",
    ];
    if unread != expected || !ran.mails.is_empty() {
        return Err(format!("expected {expected:?}, found {unread:?}"));
    }
    let (said, is_changed) =
        names.clean("at /x it was \"planted-password\" and http://h/invited/1/2 for a1b2c3d4e5f6");
    let clean =
        "at /x it was \"(a private value of the set)\" and (an invitation's link) for <name 1>";
    if said != clean || !is_changed {
        return Err(format!("expected `{clean}`, found `{said}`"));
    }
    // A run's own revision is let through in its one place, and nowhere else.
    let revision = "a1".repeat(20);
    let line = format!("{{\"revision\":\"git:{revision}\"}}");
    let is_caught = |text: &str| scan::found(&scan::known(text, &revision), &[]).is_some();
    let others = [
        format!("{{\"revision\":\"git:{}\"}}", "b2".repeat(20)),
        format!("{{\"said\":\"git:{revision}\"}}"),
        format!("{line}{line}"),
    ];
    if is_caught(&line) || !others.iter().all(|text| is_caught(text)) {
        return Err("only the known revision is let through, once".to_owned());
    }
    Ok(())
}

/// The state of a table of one app, by the lines a copy is asked for.
fn state(rows: &[&str]) -> Result<State, String> {
    let mut lines = String::new();
    for column in ["id", "title", "password"] {
        lines.push_str(&format!(
            "{{\"what\":\"column\",\"table\":\"users\",\"column\":\"{column}\"}}\n"
        ));
    }
    for row in rows {
        lines.push_str(&format!(
            "{{\"what\":\"row\",\"table\":\"users\",\"row\":{row}}}\n"
        ));
    }
    let raw = Raw::read(&lines).map_err(|error| error.to_string())?;
    Ok(State {
        raw,
        files: Vec::new(),
    })
}

#[test]
fn a_change_is_told_by_its_row_and_its_columns() -> Result<(), String> {
    let hash = |letter: &str| format!("$2y$12${}", letter.repeat(53));
    let row = |id: &str, title: &str, hash: &str| {
        format!("{{\"id\":\"{id}\",\"title\":\"{title}\",\"password\":\"{hash}\"}}")
    };
    let (one, two) = (hash("a"), hash("b"));
    let before = state(&[&row("1", "old", &one), &row("2", "gone", &one)])?;
    let after = state(&[&row("1", "new", &two), &row("3", TAG, &one)])?;
    let mut unread = Vec::new();
    let effects = before.against(&after, &mut Names::default(), &mut unread);
    let found = serde_json::to_value(&effects.tables).map_err(|error| error.to_string())?;
    let expected = serde_json::json!({ "users": {
        "added": { "3": { "id": "3", "password": "<bcrypt>", "title": "<name 1>" } },
        "removed": { "2": { "id": "2", "password": "<bcrypt>", "title": "gone" } },
        "changed": { "1": { "title": ["old", "new"] } },
    }});
    if found != expected || !unread.is_empty() {
        return Err(format!("expected {expected}, found {found}, {unread:?}"));
    }
    if format!("{before:?}").contains("$2y$") {
        return Err("a row is told by `Debug`".to_owned());
    }
    Ok(())
}

#[test]
fn a_case_that_passed_after_an_assertion_was_asked_again_is_a_pass() -> Result<(), String> {
    let root = support::scratch("results-again")?;
    let mut made = Made::new()?;
    let seen = made.case(0)?;
    let mut first = seen.assertions.clone();
    for one in &mut first {
        one.held = false;
    }
    first.append(&mut seen.assertions);
    seen.assertions = first;
    let read = Results::read(&made.put(&root, "again")?).map_err(|error| error.to_string())?;
    let verdicts: BTreeMap<&str, String> = CASES
        .into_iter()
        .filter_map(|case| Some((case, read.cases.get(case)?.to_string())))
        .collect();
    let pass = Verdict::Pass.to_string();
    if verdicts.values().all(|verdict| *verdict == pass) && verdicts.len() == CASES.len() {
        Ok(())
    } else {
        Err(format!("each must pass, and was {verdicts:?}"))
    }
}

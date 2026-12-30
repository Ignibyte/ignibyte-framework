//! A run that an older `ignibyte` completed. Its record has the digest the
//! rule of its day gave, when a Markdown file at an app's top was counted. The
//! wall and the hook hold it by that rule, whole, and refuse what they refuse
//! of any other run.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;

use rustal_wf::Counting;
use rustal_wf::digest;

use crate::guard;
use crate::support;
use crate::wall;
use crate::wall::WHOLE;
use crate::workflow;

/// Why a commit that no run made is refused.
const NONE: &str = "no completed run made it what it is";

/// The answer for the commit of the run the pins work.
const HELD: &str = "is the run `clear-the-list`, complete";

/// A change made to an app.
type Change = fn(&Path) -> Result<(), String>;

/// A scratch app named `name` with Markdown at its top and in `src/`, all of
/// it committed.
fn lettered(name: &str) -> Result<PathBuf, String> {
    let app = workflow::committed(name)?;
    for path in ["LICENSE.md", "HANDWRITTEN.md", "src/notes.md"] {
        wall::put(&app, path, "As it was.\n")?;
    }
    wall::save(&app, "its letters")?;
    Ok(app)
}

/// The digest an older `ignibyte` took of the files in `app`. It is worked out
/// here from git's own listing, and not asked of the code it holds.
fn older(app: &Path) -> Result<String, String> {
    workflow::git(app, &["add", "--all"])?;
    let output = Command::new("git")
        .args(["ls-files", "--stage", "-z"])
        .current_dir(app)
        .output()
        .map_err(|error| format!("cannot run git: {error}"))?;
    let listed = String::from_utf8_lossy(&output.stdout).into_owned();
    let mut lines = Vec::new();
    for entry in listed.split_terminator('\0') {
        let (meta, path) = entry
            .split_once('\t')
            .ok_or_else(|| format!("git lists `{entry}`, with no path"))?;
        let (held, _) = meta
            .rsplit_once(' ')
            .ok_or_else(|| format!("git lists `{meta}`, with no stage"))?;
        let left_out = ["docs/", "runs/", "specs/", "vibe/", "README.md", "GAPS.md"];
        if !left_out.iter().any(|start| path.starts_with(start)) {
            lines.push(format!("{path}\0{held}\n"));
        }
    }
    lines.sort();
    Ok(digest(&lines.concat()))
}

/// Writes the record of the run of `app` as an older `ignibyte` had it once
/// `phases` passed on the files as they are; `record` is the real one's text.
fn completed(app: &Path, record: &str, phases: &[&str]) -> Result<(), String> {
    let tree = older(app)?;
    if tree == wall::field(record, "tree") {
        return Err("the two rules must give two digests, or the case shows nothing".to_owned());
    }
    let whole = wall::told_by(record, phases, |_| tree.clone());
    wall::put(app, workflow::RECORD, &whole)
}

/// No change.
const NOTHING: Change = |_| Ok(());

/// Adds a line to the file `path` of `app`.
fn lengthen(app: &Path, path: &str) -> Result<(), String> {
    let text = wall::text(app, path)?;
    wall::put(app, path, &format!("{text}// more\n"))
}

/// Commits the file `path` of `app`, and nothing else.
fn save_alone(app: &Path, path: &str) -> Result<(), String> {
    workflow::git(app, &["reset", "--quiet"])?;
    workflow::git(app, &["add", "--", path])?;
    workflow::git(app, &["commit", "--quiet", "--message", "between"])
}

#[test]
fn a_run_of_an_older_rule_is_held() -> Result<(), String> {
    let changes: [(&str, Change); 2] = [
        ("older-holds", NOTHING),
        ("older-holds-prose", |app| lengthen(app, "HANDWRITTEN.md")),
    ];
    for (name, change) in changes {
        let app = lettered(name)?;
        let record = wall::planned_in(&app, change)?;
        completed(&app, &record, &WHOLE)?;
        wall::save(&app, "the change")?;
        wall::answers(&app, Ok(HELD))?;
    }
    Ok(())
}

#[test]
fn a_history_of_both_rules_is_held() -> Result<(), String> {
    const NEXT: &str = "keep-the-list";
    let app = lettered("older-mixed")?;
    let record = wall::planned_in(&app, NOTHING)?;
    let begin = wall::field(&record, "base");
    completed(&app, &record, &WHOLE)?;
    wall::save(&app, "an older run")?;
    lengthen(&app, "HANDWRITTEN.md")?;
    wall::save(&app, "a document")?;
    wall::answers(&app, Ok("changes nothing of the app"))?;

    support::done(&app, &["wf", "start", NEXT])?;
    workflow::spec_named(&app, NEXT)?;
    support::edit(&app, "product/product.toml", "A person", "Somebody")?;
    support::done(&app, &["wf", "pass"])?;
    let path = format!("runs/{NEXT}.run.jsonl");
    let next = wall::text(&app, &path)?;
    let spec = format!("specs/{NEXT}.spec.toml");
    support::edit(&app, &spec, "state = \"open\"", "state = \"done\"")?;
    wall::put(&app, &path, &wall::told(&next, &WHOLE))?;
    wall::save(&app, "a run of today's")?;
    let all = support::done(&app, &["wf", "wall", "--since", &begin])?.stdout;
    let wanted = [
        HELD,
        "changes nothing of the app",
        "is the run `keep-the-list`",
    ];
    let told: Vec<&str> = all.lines().collect();
    if told.len() != wanted.len()
        || !told
            .iter()
            .zip(wanted)
            .all(|(line, want)| line.contains(want))
    {
        return Err(format!("the wall must hold {wanted:?}, in order: {all}"));
    }

    // Planned with an older `ignibyte`, and code passed with today's.
    let app = lettered("older-planned")?;
    let record = wall::planned_in(&app, NOTHING)?;
    let (plan, code) = (older(&app)?, wall::field(&record, "tree"));
    let both = wall::told_by(&record, &WHOLE, |phase| {
        if phase == "plan" { &plan } else { &code }.clone()
    });
    wall::put(&app, workflow::RECORD, &both)?;
    wall::save(&app, "a run of both")?;
    wall::answers(&app, Ok(HELD))
}

#[test]
fn what_an_older_run_did_not_pass_on_is_refused() -> Result<(), String> {
    let changes: [(&str, Change); 7] = [
        ("older-added", |app| wall::put(app, "src/more.rs", "")),
        ("older-edited", |app| lengthen(app, "src/lib.rs")),
        ("older-removed", |app| {
            fs::remove_file(app.join("src/console/mod.rs")).map_err(|error| error.to_string())
        }),
        ("older-mode", |app| {
            fs::set_permissions(app.join("src/lib.rs"), fs::Permissions::from_mode(0o755))
                .map_err(|error| error.to_string())
        }),
        ("older-nested", |app| lengthen(app, "src/notes.md")),
        // Today's rule does not count it. The one the run was hashed by did.
        ("older-license", |app| lengthen(app, "LICENSE.md")),
        ("older-prose", |app| lengthen(app, "HANDWRITTEN.md")),
    ];
    for (name, change) in changes {
        let app = lettered(name)?;
        let record = wall::planned_in(&app, NOTHING)?;
        completed(&app, &record, &WHOLE)?;
        change(&app)?;
        wall::save(&app, "more than was tested")?;
        wall::answers(&app, Err(NONE)).map_err(|error| format!("{name}: {error}"))?;
    }
    Ok(())
}

#[test]
fn a_commit_between_is_judged_by_the_rule_of_the_run() -> Result<(), String> {
    // The file committed alone between the run's base and its commit, whether
    // the run is an older one, and the answer.
    let counted = "tests/product/shared.ts";
    let cases = [
        ("older-between-app", counted, true, Err(NONE)),
        ("older-between-prose", "HANDWRITTEN.md", true, Err(NONE)),
        ("today-between-app", counted, false, Err(NONE)),
        ("today-between-prose", "HANDWRITTEN.md", false, Ok(HELD)),
    ];
    for (name, path, is_older, wanted) in cases {
        let app = lettered(name)?;
        // The run's own tree has the file as it is committed between, so its
        // base alone tells.
        let record = wall::planned_in(&app, |app| lengthen(app, path))?;
        save_alone(&app, path)?;
        if is_older {
            completed(&app, &record, &WHOLE)?;
        } else {
            wall::put(&app, workflow::RECORD, &wall::told(&record, &WHOLE))?;
        }
        wall::save(&app, "the change")?;
        wall::answers(&app, wanted).map_err(|error| format!("{name}: {error}"))?;
    }
    Ok(())
}

#[test]
fn an_older_run_whose_evidence_fails_is_refused() -> Result<(), String> {
    let skipped = ["plan", "code", "document", "complete"];
    let ruler: Change = |app| {
        let format = wall::text(app, "rustfmt.toml")?;
        wall::put(app, "rustfmt.toml", &format!("{format}# wider\n"))
    };
    let reopened: Change =
        |app| support::edit(app, wall::SPEC, "state = \"done\"", "state = \"open\"");
    let promised: Change = |app| {
        let record = wall::text(app, workflow::RECORD)?;
        let other = record.replace(&wall::field(&record, "promise"), "sha256:0");
        let tree = wall::field(&record, "tree");
        let whole = wall::told_by(&other, &WHOLE, |_| tree.clone());
        wall::put(app, workflow::RECORD, &whole)
    };
    // What is changed before the run's tree is hashed, the phases that passed,
    // what is changed after, and the reason.
    let cases: [(&str, Change, &[&str], Change, &str); 5] = [
        ("older-open", NOTHING, &["plan"], NOTHING, "is at `code`"),
        (
            "older-skipped",
            NOTHING,
            &skipped,
            NOTHING,
            "`document` is out of order",
        ),
        ("older-state", NOTHING, &WHOLE, reopened, "is not done"),
        (
            "older-promise",
            NOTHING,
            &WHOLE,
            promised,
            "is not the one the run was planned with",
        ),
        (
            "older-ruler",
            ruler,
            &WHOLE,
            NOTHING,
            "rustfmt.toml measures the app and is changed",
        ),
    ];
    for (name, first, phases, after, reason) in cases {
        let app = lettered(name)?;
        let record = wall::planned_in(&app, NOTHING)?;
        first(&app)?;
        completed(&app, &record, phases)?;
        after(&app)?;
        wall::save(&app, "the change")?;
        wall::answers(&app, Err(reason)).map_err(|error| format!("{name}: {error}"))?;
    }
    Ok(())
}

#[test]
fn an_older_record_only_grows_and_is_of_one_commit() -> Result<(), String> {
    const LOST: &str = "lost a line it had";
    let app = lettered("older-grows")?;
    let record = wall::planned_in(&app, NOTHING)?;
    completed(&app, &record, &WHOLE)?;
    wall::save(&app, "the change")?;
    let whole = wall::text(&app, workflow::RECORD)?;
    wall::put(
        &app,
        workflow::RECORD,
        &whole.replace("00:00:00Z", "00:00:01Z"),
    )?;
    wall::save(&app, "the record edited")?;
    wall::answers(&app, Err(LOST))?;
    workflow::git(&app, &["reset", "--quiet", "--hard", "HEAD~1"])?;
    fs::remove_file(app.join(workflow::RECORD)).map_err(|error| error.to_string())?;
    wall::save(&app, "the record gone")?;
    wall::answers(&app, Err(LOST))?;

    workflow::git(&app, &["reset", "--quiet", "--hard", "HEAD~1"])?;
    support::edit(&app, "product/product.toml", "A person", "One person")?;
    wall::save(&app, "undone")?;
    wall::answers(&app, Err(NONE))?;
    support::edit(&app, "product/product.toml", "One person", "A person")?;
    wall::save(&app, "made again")?;
    wall::answers(&app, Err(NONE))
}

#[test]
fn the_hook_lets_an_older_completed_run_be_committed() -> Result<(), String> {
    let app = lettered("older-hook")?;
    let record = wall::planned_in(&app, NOTHING)?;
    completed(&app, &record, &WHOLE)?;
    workflow::git(&app, &["add", "--all"])?;
    let commit = guard::bash(&app, "git commit -m x");
    guard::answers(&app, &commit, None)?;
    wall::put(&app, "src/late.rs", "")?;
    guard::answers(&app, &commit, Some(NONE))
}

#[test]
fn a_rule_of_what_is_counted_does_not_move() -> Result<(), String> {
    // A path, whether today's rule counts it, and whether the one before did.
    let cases = [
        ("src/app.rs", true, true),
        ("src/notes.md", true, true),
        ("product/notes.md", true, true),
        ("tests/product/app.ts", true, true),
        ("database/migrations/a.rs", true, true),
        ("resources/views/pages/a.html", true, true),
        ("Cargo.toml", true, true),
        ("Cargo.lock", true, true),
        ("AGENTS.md", true, true),
        ("CLAUDE.md", true, true),
        (".claude/settings.json", true, true),
        (".gitignore", true, true),
        ("docs/.gitignore", true, true),
        ("vibe/.gitattributes", true, true),
        ("HANDWRITTEN.txt", true, true),
        ("LICENSE", true, true),
        ("LICENSE.md", false, true),
        ("HANDWRITTEN.md", false, true),
        ("NOTES.MD", false, true),
        ("README.md", false, false),
        ("GAPS.md", false, false),
        ("docs/guide.md", false, false),
        ("vibe/a.html", false, false),
        ("specs/a.spec.toml", false, false),
        ("runs/a.run.jsonl", false, false),
    ];
    for (path, now, before) in cases {
        let found = Counting::ALL.map(|rule| rule.counts(path));
        if found != [now, before] {
            return Err(format!(
                "{path} is counted {found:?} by {:?}, and not {:?}. Records have digests by \
                 each rule: keep the rule as it was as a `Counting` of its own, beside the new one",
                Counting::ALL,
                [now, before]
            ));
        }
    }
    Ok(())
}

/// The events of `record`, each the JSON of its own fields.
fn told(record: &str) -> Vec<String> {
    record
        .lines()
        .filter_map(|line| {
            let (_, rest) = line.split_once("\",")?;
            let (event, _) = rest.rsplit_once(",\"previous\":")?;
            Some(event.to_owned())
        })
        .collect()
}

#[test]
fn a_run_open_across_the_upgrade_is_asked_when_it_plans() -> Result<(), String> {
    // At `plan`, with a draft from before: it is asked, and can finish.
    let app = workflow::committed("older-open-plan")?;
    support::done(&app, &["wf", "start", workflow::NAME])?;
    let begun = wall::text(&app, workflow::RECORD)?;
    workflow::spec(&app)?;
    let spec = wall::text(&app, wall::SPEC)?;
    let (before, _) = spec.split_once("\n[[decision]]").ok_or("no decision")?;
    wall::put(&app, wall::SPEC, before)?;
    support::done(&app, &["regenerate"])?;
    wall::put(&app, workflow::RECORD, &begun)?;
    fs::remove_dir_all(app.join("target/ignibyte")).map_err(|error| error.to_string())?;
    workflow::held(&app, &["wf", "pass"], "unread rule:own-tasks")?;
    fs::remove_file(app.join(wall::SPEC)).map_err(|error| error.to_string())?;
    let record = "specs/clear-the-list.spec.jsonl";
    fs::remove_file(app.join(record)).map_err(|error| error.to_string())?;
    workflow::spec(&app)?;
    support::done(&app, &["wf", "pass"])?;

    // At `code`, planned before: nothing is asked until its plan is opened again.
    let app = workflow::committed("older-open-code")?;
    let record = wall::planned_in(&app, NOTHING)?;
    support::edit(&app, wall::SPEC, "state = \"done\"", "state = \"open\"")?;
    let spec = wall::text(&app, wall::SPEC)?;
    let (before, _) = spec.split_once("\n[[decision]]").ok_or("no decision")?;
    wall::put(&app, wall::SPEC, before)?;
    support::done(&app, &["regenerate"])?;
    wall::put(&app, workflow::RECORD, &wall::told(&record, &["plan"]))?;
    let said = support::done(&app, &["wf", "status"])?.stdout;
    if !said.contains("at `code`") || said.contains("unread") || said.contains("undecided") {
        return Err(format!("a plan from before is not judged anew: {said}"));
    }
    support::done(&app, &["wf", "reopen", "plan", "--because", "more to tell"])?;
    workflow::held(&app, &["wf", "pass"], "unread rule:own-tasks")
}

#[test]
fn the_decisions_of_a_commit_are_replayed_from_git() -> Result<(), String> {
    let app = workflow::committed("older-decisions")?;
    let record = wall::planned_in(&app, NOTHING)?;
    let hash = record
        .split_once("source:own-tasks@1 now ")
        .and_then(|(_, after)| after.split(' ').next())
        .ok_or_else(|| format!("the plan keeps what it rests on: {record}"))?
        .to_owned();
    let (tree, promise) = (
        wall::field(&record, "tree"),
        wall::field(&record, "promise"),
    );
    let mut events = told(&record);
    for phase in ["code", "test", "document", "complete"] {
        events.push(workflow::passed(phase, &tree, &promise));
    }
    let another = digest("another passage");
    let without = |name: &str| -> Vec<String> {
        let mark = format!("\"event\":\"{name}\"");
        let kept = events.iter().filter(|event| !event.contains(&mark));
        kept.cloned().collect()
    };
    let last = |name: &str| -> Vec<String> {
        let mark = format!("\"event\":\"{name}\"");
        let mut kept = without(name);
        let moved = events.iter().filter(|event| event.contains(&mark)).cloned();
        let at = kept.iter().position(|event| event.contains("\"passed\""));
        let at = at.unwrap_or(kept.len());
        kept.splice(at..at, moved);
        kept
    };
    let swapped: Vec<String> = events
        .iter()
        .map(|event| event.replace(&hash, &another))
        .collect();
    let unkept: Vec<String> = events
        .iter()
        .map(|event| event.replace("source:own-tasks@1 now ", "note:own-tasks@1 now "))
        .collect();
    let cases: [(&str, Vec<String>, Result<&str, &str>); 5] = [
        ("whole", events.clone(), Ok(HELD)),
        (
            "another-digest",
            swapped,
            Err("`own-tasks@1` rests on rule:own-tasks"),
        ),
        (
            "no-return",
            without("returned"),
            Err("`own-tasks@1` did not follow rule:own-tasks"),
        ),
        (
            "return-after",
            last("returned"),
            Err("`own-tasks@1` did not follow rule:own-tasks"),
        ),
        (
            "not-kept",
            unkept,
            Err("did not rest `own-tasks@1` on rule:own-tasks"),
        ),
    ];
    for (name, events, wanted) in cases {
        let copy = support::scratch(&format!("older-decisions-{name}"), &app)?;
        let lines: Vec<&str> = events.iter().map(String::as_str).collect();
        wall::put(&copy, workflow::RECORD, &workflow::forged(&lines))?;
        wall::save(&copy, "the change")?;
        wall::answers(&copy, wanted).map_err(|error| format!("{name}: {error}"))?;
    }
    Ok(())
}

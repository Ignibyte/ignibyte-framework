//! `ignibyte wf`: what begins a run, what holds its plan, and that a record
//! which breaks a law, or was edited, is refused whoever wrote it. The
//! phases after plan build the app, so `bin/new-app.sh` works a whole run.

use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;

use rustal_wf::digest;

use crate::client::Client;
use crate::product;
use crate::support;

/// The record of the run the pins work.
pub(crate) const RECORD: &str = "runs/clear-the-list.run.jsonl";

/// The name of the run, and of its spec.
pub(crate) const NAME: &str = "clear-the-list";

/// Runs git with `arguments` in `app`, as nobody in particular.
pub(crate) fn git(app: &Path, arguments: &[&str]) -> Result<(), String> {
    let output = Command::new("git")
        .args([
            "-c",
            "user.name=pin",
            "-c",
            "user.email=pin@example.invalid",
        ])
        .args(arguments)
        .current_dir(app)
        .output()
        .map_err(|error| format!("cannot run git: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "git {}: {}",
            arguments.join(" "),
            String::from_utf8_lossy(&output.stderr)
        ))
    }
}

/// A scratch app named `name`, the product's golden, in a repository of its
/// own with one commit.
pub(crate) fn committed(name: &str) -> Result<PathBuf, String> {
    let app = support::scratch(name, &product::golden())?;
    git(&app, &["init", "--quiet", "--initial-branch", "main"])?;
    git(&app, &["add", "--all"])?;
    git(&app, &["commit", "--quiet", "--message", "as it was"])?;
    Ok(app)
}

/// The questions a spec is asked.
const QUESTIONS: [&str; 7] = [
    "see", "change", "private", "delete", "told", "kept", "amount",
];

/// What the run's change touches, as `ignibyte wf read` is asked for it.
const TOUCHED: &str = "--for 'a finished task leaves the list' capability:finish-task \
                       capability:finish-task/from-the-list rule:own-tasks entity:Task \
                       page:tasks/index";

/// The decision its spec makes on the rule it touches.
const DECISION: &str = r#"
[[decision]]
id = "own-tasks"
revision = 1
says = "A finished task is still its owner's alone."
because = "keeps"
from = ["rule:own-tasks"]
holds = ["scenario:finish-task/from-the-list"]
"#;

/// Makes the spec `name` in `app`, with an answer to each of `answered`, as an agent does
/// that first read what the change touches and then decided on it.
fn asked(app: &Path, name: &str, answered: &[&str]) -> Result<String, String> {
    let answers: Vec<String> = answered
        .iter()
        .map(|question| format!("--answer={question}=as it is"))
        .collect();
    let mut arguments = vec![
        "make:spec",
        name,
        "--intent",
        "A finished task leaves the list.",
        "--capability",
        "finish-task",
    ];
    arguments.extend(answers.iter().map(String::as_str));
    let words: Vec<String> = arguments.iter().map(|word| format!("'{word}'")).collect();
    let mut agent = Client::fresh(app);
    agent.learn(TOUCHED)?;
    let (said, _) = agent.bash(&format!("ignibyte {}", words.join(" ")))?;
    let path = format!("specs/{name}.spec.toml");
    let spec = fs::read_to_string(app.join(&path)).map_err(|_| format!("{path}: {said}"))?;
    agent.write(&path, &format!("{spec}{DECISION}"))?;
    agent.bash("ignibyte regenerate")?;
    Ok(said)
}

/// Makes the run's spec in `app`, with every question answered.
pub(crate) fn spec(app: &Path) -> Result<(), String> {
    spec_named(app, NAME)
}

/// Makes the spec `name` in `app`, with every question answered.
pub(crate) fn spec_named(app: &Path, name: &str) -> Result<(), String> {
    asked(app, name, &QUESTIONS).map(|_| ())
}

/// Holds `wf <arguments>` in `app` to exit 1 with `wanted` in its reason. A
/// phase that is held writes a line, so the files are not compared.
pub(crate) fn held(app: &Path, arguments: &[&str], wanted: &str) -> Result<(), String> {
    let run = support::run(app, arguments)?;
    if run.code == Some(1) && run.stderr.contains(wanted) {
        Ok(())
    } else {
        Err(format!(
            "`ignibyte {}` must refuse with `{wanted}`; it exited {:?}: {}{}",
            arguments.join(" "),
            run.code,
            run.stdout,
            run.stderr
        ))
    }
}

/// Holds `wf status` in `app` to saying `wanted`.
pub(crate) fn says(app: &Path, wanted: &str) -> Result<(), String> {
    let said = support::done(app, &["wf", "status"])?.stdout;
    if said.contains(wanted) {
        Ok(())
    } else {
        Err(format!("`wf status` must say `{wanted}`: {said}"))
    }
}

#[test]
fn a_run_begins_from_a_commit_and_one_at_a_time() -> Result<(), String> {
    let app = committed("wf-start")?;
    support::refused(
        &app,
        &["wf", "start", "Clear List"],
        &["is not a run's name"],
    )?;
    support::refused(&app, &["wf", "pass"], &["no run is open"])?;
    fs::write(app.join("src/left.rs"), "").map_err(|error| error.to_string())?;
    support::refused(
        &app,
        &["wf", "start", NAME],
        &["differs from its last commit", "src/left.rs"],
    )?;
    fs::remove_file(app.join("src/left.rs")).map_err(|error| error.to_string())?;
    // What an agent says `ignibyte` lacks, written since the last commit, is no
    // change of a run's.
    fs::write(app.join("GAPS.md"), "# Gaps\n\n- A gap.\n").map_err(|error| error.to_string())?;
    support::done(&app, &["wf", "start", NAME])?;
    says(&app, "run `clear-the-list`, at `plan`")?;
    held(
        &app,
        &["wf", "start", "another"],
        "`clear-the-list` is open",
    )?;

    let bare = support::scratch("wf-no-commit", &product::golden())?;
    git(&bare, &["init", "--quiet"])?;
    held(&bare, &["wf", "start", NAME], "no commit to begin from")
}

#[test]
fn a_plan_waits_for_its_questions() -> Result<(), String> {
    let app = committed("wf-questions")?;
    let file = "specs/clear-the-list.spec.toml";
    support::done(&app, &["wf", "start", NAME])?;
    let (_, others) = QUESTIONS.split_at(1);
    let said = asked(&app, NAME, others)?;
    if !said.contains("`[answers.see]`: Who may see it?") || said.contains("[answers.change]") {
        return Err(format!(
            "make:spec must name the question left open: {said}"
        ));
    }
    held(&app, &["wf", "pass"], "`[answers.see]`: Who may see it?")?;
    support::edit(
        &app,
        file,
        "says = \"\"\nby = \"assumed\"",
        "says = \"any signed-in user\"\nby = \"assumed\"",
    )?;
    held(&app, &["wf", "pass"], "clear-the-list.spec.jsonl")?;
    support::done(&app, &["regenerate"])?;
    let passed = support::done(&app, &["wf", "pass"])?.stdout;
    if !passed.contains("nobody said these") || !passed.contains("  see: any signed-in user") {
        return Err(format!(
            "a plan that passes must show what it assumes: {passed}"
        ));
    }
    says(&app, "  see: any signed-in user")?;
    support::edit(
        &app,
        file,
        "says = \"any signed-in user\"\nby = \"assumed\"",
        "says = \"any signed-in user\"\nby = \"request\"",
    )?;
    if support::done(&app, &["wf", "status"])?
        .stdout
        .contains("nobody said these")
    {
        return Err("what was asked for must not be shown as assumed".to_owned());
    }
    Ok(())
}

#[test]
fn a_plan_is_held_until_it_is_told_and_nothing_is_built() -> Result<(), String> {
    let app = committed("wf-plan")?;
    support::done(&app, &["wf", "start", NAME])?;
    held(&app, &["wf", "pass"], "the spec is not written")?;
    spec(&app)?;
    let early = app.join("src/early.rs");
    fs::write(&early, "").map_err(|error| error.to_string())?;
    held(
        &app,
        &["wf", "pass"],
        "src/early.rs is changed, and the plan has not passed",
    )?;
    fs::remove_file(&early).map_err(|error| error.to_string())?;
    support::done(&app, &["wf", "pass"])?;
    says(&app, "at `code`")?;
    held(
        &app,
        &["wf", "pass", "--because", "x"],
        "the run is at `code`",
    )?;
    held(
        &app,
        &["wf", "reopen", "code", "--because", "x"],
        "a run goes back to `plan` or `code`, from a later phase",
    )?;
    support::done(&app, &["wf", "note", "The list is read by its owner."])?;
    support::done(&app, &["wf", "reopen", "plan", "--because", "more to tell"])?;
    says(&app, "`plan` opened again: more to tell")?;
    support::done(&app, &["wf", "abandon", "--because", "not now"])?;
    held(&app, &["wf", "note", "x"], "no run is open")?;
    let record = fs::read_to_string(app.join(RECORD)).map_err(|error| error.to_string())?;
    let events: Vec<&str> = record
        .lines()
        .filter_map(|line| line.split_once("\"event\":\"")?.1.split('"').next())
        .collect();
    let wanted = [
        "begun",
        "held",
        "read",
        "returned",
        "decided",
        "held",
        "passed",
        "noted",
        "reopened",
        "abandoned",
    ];
    if events == wanted {
        Ok(())
    } else {
        Err(format!("the record must tell {wanted:?}: {events:?}"))
    }
}

#[test]
fn a_plan_is_held_for_what_the_app_has_and_the_model_leaves_out() -> Result<(), String> {
    const CAPABILITY: &str = "product/capabilities/finish-task.toml";
    let app = committed("wf-untold")?;
    fs::write(app.join("surface.jsonl"), product::SURFACE).map_err(|error| error.to_string())?;
    git(&app, &["add", "--all"])?;
    git(&app, &["commit", "--quiet", "--message", "its surface"])?;
    support::done(&app, &["wf", "start", NAME])?;
    // A page the change is to take away was told where the change began.
    support::edit(&app, CAPABILITY, "\"page:tasks/index\", ", "")?;
    spec(&app)?;
    held(
        &app,
        &["wf", "pass"],
        "untold page:welcome: no capability uses it",
    )?;
    let file = app.join("product/product.toml");
    let model = fs::read_to_string(&file).map_err(|error| error.to_string())?;
    let told = format!("{model}\n[[untold]]\nuse = \"page:welcome\"\nreason = \"a first page\"\n");
    fs::write(&file, told).map_err(|error| error.to_string())?;
    support::done(&app, &["regenerate"])?;
    support::done(&app, &["wf", "pass"])?;
    says(&app, "at `code`")
}

#[test]
fn a_plan_takes_what_a_newer_ignibyte_writes_and_nothing_else() -> Result<(), String> {
    const SCRIPT: &str = "src/http/middleware/csp.rs";
    const HOOK: &str = ".claude/settings.json";
    let app = support::scratch("wf-newer", &support::seed())?;
    support::done(&app, &["make:shell"])?;
    support::done(&app, &["make:workflow"])?;
    for command in product::MODEL {
        support::done(&app, command)?;
    }
    let read =
        |path: &str| fs::read_to_string(app.join(path)).map_err(|error| format!("{path}: {error}"));
    let put = |path: &str, text: &str| {
        fs::write(app.join(path), text).map_err(|error| format!("{path}: {error}"))
    };
    // As an older `ignibyte` wrote them: a file of the app's, and one that measures it.
    let older = read(SCRIPT)?.replace("img-src 'self' data:", "img-src 'self'");
    put(SCRIPT, &older)?;
    put(HOOK, &format!("{}\n", read(HOOK)?))?;
    git(&app, &["init", "--quiet", "--initial-branch", "main"])?;
    git(&app, &["add", "--all"])?;
    git(&app, &["commit", "--quiet", "--message", "as it was"])?;
    support::done(&app, &["wf", "start", NAME])?;
    spec(&app)?;
    put(SCRIPT, &older)?;
    held(
        &app,
        &["wf", "pass"],
        "stale src/http/middleware/csp.rs (recipe `shell`)",
    )?;
    support::done(&app, &["regenerate"])?;
    held(
        &app,
        &["wf", "pass"],
        ".claude/settings.json measures the change, and this `ignibyte` writes it anew",
    )?;
    // Named in the spec, it passes; what is built early does not, beside it.
    let path = format!("specs/{NAME}.spec.toml");
    put(
        &path,
        &read(&path)?.replace("rulers = []", &format!("rulers = [\"{HOOK}\"]")),
    )?;
    let early = "src/services/early.rs";
    support::done(&app, &["make:service", "Early", "--about", "Is early."])?;
    held(
        &app,
        &["wf", "pass"],
        &format!("{early} is changed, and the plan has not passed"),
    )?;
    git(&app, &["clean", "--quiet", "--force", "-d", "parts", "src"])?;
    git(&app, &["checkout", "--quiet", "src/lib.rs"])?;
    support::done(&app, &["regenerate"])?;
    support::done(&app, &["wf", "pass"])?;
    says(&app, "at `code`")
}

#[test]
fn a_run_starts_beside_what_a_newer_ignibyte_writes_and_nothing_else() -> Result<(), String> {
    const SCRIPT: &str = "src/http/middleware/csp.rs";
    let app = support::scratch("wf-start-newer", &support::seed())?;
    support::done(&app, &["make:shell"])?;
    for command in product::MODEL {
        support::done(&app, command)?;
    }
    let read =
        |path: &str| fs::read_to_string(app.join(path)).map_err(|error| format!("{path}: {error}"));
    let put = |path: &str, text: &str| {
        fs::write(app.join(path), text).map_err(|error| format!("{path}: {error}"))
    };
    // As an older `ignibyte` wrote it, committed; then written anew.
    put(
        SCRIPT,
        &read(SCRIPT)?.replace("img-src 'self' data:", "img-src 'self'"),
    )?;
    git(&app, &["init", "--quiet", "--initial-branch", "main"])?;
    git(&app, &["add", "--all"])?;
    git(&app, &["commit", "--quiet", "--message", "as it was"])?;
    support::done(&app, &["regenerate"])?;
    // A hand's edit of a generated file is still a change of the app's.
    let written = read(SCRIPT)?;
    put(SCRIPT, &format!("{written}\n"))?;
    support::refused(
        &app,
        &["wf", "start", NAME],
        &["differs from its last commit", SCRIPT],
    )?;
    put(SCRIPT, &written)?;
    support::done(&app, &["wf", "start", NAME])?;
    says(&app, "run `clear-the-list`, at `plan`")
}

/// A record of `events`, each the JSON of its own fields, hashed and chained
/// as the engine does it, whatever they say.
pub(crate) fn forged(events: &[&str]) -> String {
    let mut previous = "none".to_owned();
    let mut out = String::new();
    for event in events {
        let open = format!("{{\"at\":\"2026-12-15T00:00:00Z\",{event},\"previous\":\"{previous}\"");
        previous = digest(&format!("{open}}}"));
        out.push_str(&format!("{open},\"hash\":\"{previous}\"}}\n"));
    }
    out
}

/// The fields of a pass of `phase` on `tree` and `promise`.
pub(crate) fn passed(phase: &str, tree: &str, promise: &str) -> String {
    format!(
        "\"event\":\"passed\",\"phase\":\"{phase}\",\"tree\":\"{tree}\",\"promise\":\
         \"{promise}\",\"proofs\":[]"
    )
}

#[test]
fn a_record_that_breaks_a_law_is_refused() -> Result<(), String> {
    let app = committed("wf-laws")?;
    let begun = "\"event\":\"begun\",\"run\":\"clear-the-list\",\"base\":\"abc\"";
    let reopened = "\"event\":\"reopened\",\"phase\":\"code\",\"because\":\"x\"";
    let noted = "\"event\":\"noted\",\"note\":\"x\"";
    let held = "\"event\":\"held\",\"phase\":\"test\",\"reasons\":[]";
    let [plan, code, test, document, complete] =
        ["plan", "code", "test", "document", "complete"].map(|phase| passed(phase, "t", "p"));
    let (other_tree, other_promise) = (passed("test", "u", "p"), passed("code", "t", "q"));
    let whole: [&str; 6] = [begun, &plan, &code, &test, &document, &complete];
    // The events, and the reason.
    let cases: [(&[&str], &str); 10] = [
        (&[&plan], "the run has not begun"),
        (&[begun, begun], "the run has begun"),
        (
            &[begun, &code],
            "`code` is out of order: the run is at `plan`",
        ),
        (
            &[begun, &plan, &code, &document],
            "`document` is out of order: the run is at `test`",
        ),
        (
            &[begun, &plan, &code, &test, &complete],
            "`complete` is out of order: the run is at `document`",
        ),
        (&[begun, &plan, held], "`test` is out of order"),
        (
            &[begun, &plan, &other_promise],
            "`code` is of another promise than the one planned",
        ),
        (
            &[begun, &plan, &code, &other_tree],
            "`test` is of another tree",
        ),
        (
            &[begun, &plan, &code, &test, reopened, &document],
            "`document` is out of order: the run is at `code`",
        ),
        (&[&whole[..], &[noted]].concat(), "the run has ended"),
    ];
    fs::create_dir_all(app.join("runs")).map_err(|error| error.to_string())?;
    let file = app.join(RECORD);
    for (events, reason) in cases {
        fs::write(&file, forged(events)).map_err(|error| error.to_string())?;
        support::refused(
            &app,
            &["wf", "status"],
            &[&format!("{RECORD} is not a run's record"), reason],
        )?;
    }
    // The same hand writes one that keeps them, so it is the law that
    // refused the others.
    fs::write(&file, forged(&whole)).map_err(|error| error.to_string())?;
    says(&app, "no run is open")
}

#[test]
fn a_record_that_was_edited_is_refused() -> Result<(), String> {
    let app = committed("wf-edited")?;
    support::done(&app, &["wf", "start", NAME])?;
    for note in ["one", "two", "three"] {
        support::done(&app, &["wf", "note", note])?;
    }
    let file = app.join(RECORD);
    let whole = fs::read_to_string(&file).map_err(|error| error.to_string())?;
    let lines: Vec<&str> = whole.lines().collect();
    let [begun, one, two, three] = lines.as_slice() else {
        return Err(format!("the record must have four lines: {whole}"));
    };
    let cases = [
        (whole.replace("two", "ten"), "line 3 is not"),
        (format!("{begun}\n{one}\n{three}\n"), "line 3 is not"),
        (format!("{begun}\n{two}\n{one}\n{three}\n"), "line 2 is not"),
        (format!("{one}\n{two}\n{three}\n"), "the run has not begun"),
        (
            whole.replace("\"at\"", "\"by\":\"me\",\"at\""),
            "line 1 is not",
        ),
        (whole.trim_end().to_owned(), "line 4 is not"),
    ];
    for (text, reason) in cases {
        fs::write(&file, text).map_err(|error| error.to_string())?;
        support::refused(&app, &["wf", "status"], &[reason])?;
    }
    fs::write(app.join("runs/other.run.jsonl"), &whole).map_err(|error| error.to_string())?;
    fs::write(&file, &whole).map_err(|error| error.to_string())?;
    support::refused(
        &app,
        &["wf", "status"],
        &["is the record of the run `clear-the-list`"],
    )
}

#[test]
fn notes_written_at_once_are_each_kept_on_one_chain() -> Result<(), String> {
    /// How many write at once: enough that two meet without the lock.
    const AT_ONCE: usize = 20;
    let app = committed("wf-at-once")?;
    support::done(&app, &["wf", "start", NAME])?;
    let mut started = Vec::new();
    for nth in 0..AT_ONCE {
        let here = app.clone();
        started.push(std::thread::spawn(move || {
            Command::new(env!("CARGO_BIN_EXE_ignibyte"))
                .args(["wf", "note", &format!("note {nth}")])
                .current_dir(here)
                .output()
        }));
    }
    // The threads above each ran one `ignibyte`; join them all before reading.
    let mut failed = Vec::new();
    for handle in started {
        let output = handle
            .join()
            .map_err(|_| "a note's thread did not end".to_owned())?
            .map_err(|error| format!("cannot run ignibyte: {error}"))?;
        if !output.status.success() {
            failed.push(String::from_utf8_lossy(&output.stderr).into_owned());
        }
    }
    if !failed.is_empty() {
        return Err(format!("{} notes were refused: {failed:?}", failed.len()));
    }
    says(&app, "clear-the-list")?;
    let record = fs::read_to_string(app.join(RECORD)).map_err(|error| error.to_string())?;
    let notes = record
        .lines()
        .filter(|line| line.contains("\"note\""))
        .count();
    if notes == AT_ONCE {
        Ok(())
    } else {
        Err(format!(
            "{AT_ONCE} notes written at once, and the record keeps {notes}: {record}"
        ))
    }
}

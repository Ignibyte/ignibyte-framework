//! `ignibyte wiki revise` and `ignibyte make:guide`: a rule leads to the lines that say it
//! and to the tests that a run passed on this very tree, and a guide shows what they
//! showed. The golden, and each way that one of them can be out of date or untrue.
//!
//! The rounds of tests are written as the engine writes them: no browser runs here, so what
//! these pins hold is what `ignibyte` makes of a round, and nothing of an app.

use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;

use rustal_wf::Area;
use rustal_wf::Chain;
use rustal_wf::Observation;
use rustal_wf::Program;
use rustal_wf::Tried;

use crate::support;
use crate::wall;
use crate::workflow;

/// When each round was kept.
const AT: &str = "2026-12-15T00:00:00Z";

/// The hash of what the runs planned.
const PROMISE: &str = "sha256:promise";

/// The run that made the app.
const RUN: &str = "rank-tasks";

/// The revision.
const REVISION: &str = "docs/wiki/revision.jsonl";

/// The guide of the app's users.
const GUIDE: &str = "docs/guides/task_guide.md";

/// The guide of whoever runs it.
const OPERATING: &str = "docs/guides/running_tasks.md";

/// The specs of the scenarios, each with its first act.
const SPECS: [&str; 2] = [
    "tests/product/finish-task/from-the-list.spec.ts",
    "tests/product/send-digest/send-digest.spec.ts",
];

/// The values that the first scenario tries.
const CASES: &str = "cases = [\n    { field = \"Chore/priority\", value = \"5\", then = \"accepted\" },\n    \
                     { field = \"Chore/priority\", value = \"6\", then = \"refused\" },\n]\n";

/// What each scenario does, as its model has it.
fn tried() -> Vec<Tried> {
    let steps = [
        &[
            "/tasks",
            "open the task \"Call home\"",
            "delete it",
            "the task is no longer listed",
        ][..],
        &[
            "a user has an open task",
            "run digests:send",
            "the user has a mail naming the task",
        ],
    ];
    let named = SPECS.iter().zip(steps);
    named
        .map(|(spec, steps)| {
            let name = spec.trim_start_matches("tests/product/");
            Tried {
                name: format!("scenario:{}", name.trim_end_matches(".spec.ts")),
                held: true,
                source: None,
                steps: steps.iter().map(|step| (*step).to_owned()).collect(),
            }
        })
        .collect()
}

/// The digest of what a run counts of the last commit of `app`, as the engine takes it.
fn tree(app: &Path) -> Result<String, String> {
    let output = Command::new("git")
        .args(["ls-tree", "-r", "HEAD"])
        .current_dir(app)
        .output()
        .map_err(|error| error.to_string())?;
    let listed = String::from_utf8_lossy(&output.stdout).into_owned();
    let mut lines = Vec::new();
    let entries = listed.lines().filter_map(|line| line.split_once('\t'));
    for (held, path) in entries {
        if Area::of(path).counted() {
            lines.push(format!("{path}\0{}\n", held.replacen(" blob ", " ", 1)));
        }
    }
    lines.sort();
    Ok(rustal_wf::digest(&lines.concat()))
}

/// Writes the rounds `rounds` of the run `run` in `app`, each with its attempt and what it
/// tried, and answers the hash of the last line.
fn seen(app: &Path, run: &str, rounds: &[(usize, Vec<Tried>)]) -> Result<String, String> {
    let mut chain = Chain::default();
    let mut text = String::new();
    for (attempt, tried) in rounds {
        let mut tried = tried.clone();
        for one in &mut tried {
            let name = one.name.trim_start_matches("scenario:");
            let spec = wall::text(app, &format!("tests/product/{name}.spec.ts"))?;
            one.source = Some(rustal_wf::digest(&spec));
        }
        let round = Observation {
            run: run.to_owned(),
            attempt: *attempt,
            tree: tree(app)?,
            promise: PROMISE.to_owned(),
            programs: vec![Program {
                name: "ignibyte".to_owned(),
                version: None,
                hash: None,
            }],
            tried,
        };
        let line = chain.add(AT, round).map_err(|error| error.to_string())?;
        text.push_str(&format!("{line}\n"));
    }
    wall::put(app, &format!("runs/{run}.seen.jsonl"), &text)?;
    Ok(chain.last().unwrap_or_default().to_owned())
}

/// Writes the record of the run `run` in `app`, which passed `phases`: its pass of test
/// names the round `line`.
fn passed(app: &Path, run: &str, phases: &[&str], line: &str) -> Result<(), String> {
    passed_from(app, &head(app)?, run, phases, line)
}

/// [`passed`], of a run that began at the commit `base`.
fn passed_from(
    app: &Path,
    base: &str,
    run: &str,
    phases: &[&str],
    line: &str,
) -> Result<(), String> {
    let mut events = vec![format!(
        "\"event\":\"begun\",\"run\":\"{run}\",\"base\":\"{base}\""
    )];
    for phase in phases {
        let event = workflow::passed(phase, &tree(app)?, PROMISE);
        events.push(if *phase == "test" {
            event.replace("\"proofs\":[]", &format!("\"proofs\":[\"seen:{line}\"]"))
        } else {
            event
        });
    }
    let events: Vec<&str> = events.iter().map(String::as_str).collect();
    let record = workflow::forged(&events);
    wall::put(app, &format!("runs/{run}.run.jsonl"), &record)
}

/// The app named `name`: a chore whose priority is bounded, a rule that says so, two
/// guides, each spec written, and a completed run whose tests passed.
fn tested(name: &str) -> Result<PathBuf, String> {
    let app = workflow::committed(name)?;
    let commands: [&[&str]; 4] = [
        &[
            "make:entity",
            "Chore",
            "--field",
            "title:string",
            "--field",
            "priority:int:min(1):max(5)=3",
            "--at",
            "2026_12_15_000001",
        ],
        &[
            "make:rule",
            "priority-is-bounded",
            "--says",
            "A priority is a whole number from 1 to 5.",
            "--held-by",
            "scenario:finish-task/from-the-list",
        ],
        &[
            "make:guide",
            "TaskGuide",
            "--for",
            "user",
            "--about",
            "How a task is finished.",
            "--capability",
            "finish-task",
        ],
        &[
            "make:guide",
            "RunningTasks",
            "--for",
            "operator",
            "--about",
            "What runs by itself, and how to see it held.",
            "--capability",
            "send-digest",
            "--capability",
            "finish-task",
        ],
    ];
    for command in commands {
        support::done(&app, command)?;
    }
    let capability = "product/capabilities/finish-task.toml";
    let text = wall::text(&app, capability)?;
    wall::put(&app, capability, &format!("{text}{CASES}"))?;
    support::done(&app, &["regenerate"])?;
    for spec in SPECS {
        let text = wall::text(&app, spec)?.replace("unwritten]", "act]");
        let act = "const act = async () => {\n    for (const priority of [5, 6]) await post(priority);\n};\n";
        wall::put(&app, spec, &format!("{text}\n{act}"))?;
    }
    support::done(&app, &["wiki", "record", GUIDE, OPERATING])?;
    wall::save(&app, "the change")?;
    let line = seen(&app, RUN, &[(1, tried())])?;
    passed(&app, RUN, &wall::WHOLE, &line)?;
    Ok(app)
}

/// Holds `wiki revise` and its check in `app` to being refused for `why`, with no file
/// written.
fn damaged(app: &Path, why: &str) -> Result<(), String> {
    support::refused(app, &["wiki", "revise", "--check"], &[why])
}

#[test]
fn the_revision_and_its_guides_match_their_golden() -> Result<(), String> {
    let app = tested("guide-golden")?;
    damaged(&app, "missing docs/wiki/revision.jsonl")?;
    support::done(&app, &["wiki", "revise"])?;
    support::done(&app, &["wiki", "revise", "--check"])?;
    let first = support::tree(&app.join("docs"))?;
    support::done(&app, &["wiki", "revise"])?;
    // Only what the two commands write: the app beside it is the product's golden.
    let made = support::scratch("guide-golden-made", &app.join("guides"))?;
    let only = made.with_file_name("guide-golden-only");
    if only.exists() {
        fs::remove_dir_all(&only).map_err(|error| error.to_string())?;
    }
    support::copy(&made, &only.join("guides"))?;
    support::copy(&app.join("docs"), &only.join("docs"))?;
    if support::tree(&only.join("docs"))? != first {
        return Err("a revision made twice of one tree must have the same bytes".to_owned());
    }
    support::hold(&support::folder("recipes/guide/golden"), &only)
}

#[test]
fn a_revision_rests_on_a_pass_of_its_own_tree() -> Result<(), String> {
    let app = tested("guide-pass")?;
    support::done(&app, &["wiki", "revise"])?;
    let whole = support::tree(&app.join("docs"))?;
    // The round is there, and the process stopped before the run passed on it.
    let line = seen(&app, RUN, &[(1, tried())])?;
    let record = format!("runs/{RUN}.run.jsonl");
    fs::remove_file(app.join(&record)).map_err(|error| error.to_string())?;
    damaged(&app, "no run that stands passed")?;
    passed(&app, RUN, &["plan", "code"], &line)?;
    damaged(&app, "has not passed on it")?;
    // A pass that names another round, and one of an attempt that was reopened.
    passed(&app, RUN, &wall::WHOLE, "sha256:other")?;
    damaged(&app, "no run that stands passed")?;
    let last = seen(&app, RUN, &[(2, tried())])?;
    passed(&app, RUN, &wall::WHOLE, &last)?;
    damaged(&app, "no run that stands passed")?;
    // An older green does not cover what the open run has not settled.
    let line = seen(&app, RUN, &[(1, tried())])?;
    passed(&app, RUN, &wall::WHOLE, &line)?;
    support::done(&app, &["wiki", "revise", "--check"])?;
    let mut broken = tried();
    if let Some(one) = broken.first_mut() {
        one.held = false;
    }
    let failed = seen(&app, "narrow-tasks", &[(1, broken)])?;
    passed(&app, "narrow-tasks", &["plan", "code"], &failed)?;
    damaged(
        &app,
        "`narrow-tasks` tested this very tree, and has not passed",
    )?;
    for path in [
        "runs/narrow-tasks.run.jsonl",
        "runs/narrow-tasks.seen.jsonl",
    ] {
        fs::remove_file(app.join(path)).map_err(|error| error.to_string())?;
    }
    if support::tree(&app.join("docs"))? != whole {
        return Err("a refusal must leave each file of `docs/` as it was".to_owned());
    }
    support::done(&app, &["wiki", "revise", "--check"]).map(|_| ())
}

#[test]
fn a_round_that_is_gone_or_another_is_told_by_its_run_and_file() -> Result<(), String> {
    let app = tested("guide-unseen")?;
    support::done(&app, &["wiki", "revise"])?;
    let docs = support::tree(&app.join("docs"))?;
    let path = format!("runs/{RUN}.seen.jsonl");
    let kept = wall::text(&app, &path)?;
    let hash = wall::field(kept.lines().next_back().unwrap_or_default(), "hash");
    let passed = format!("the run `{RUN}` passed test on the line {hash} of {path}");
    let unseen = |found: &str| {
        let wants = ["unobserved: ", passed.as_str(), found, "put the file back"];
        for arguments in [&["wiki", "revise", "--check"][..], &["wiki", "revise"]] {
            support::refused(&app, arguments, &wants)?;
        }
        Ok::<(), String>(())
    };
    fs::remove_file(app.join(&path)).map_err(|error| error.to_string())?;
    unseen(&format!("{path} is not there"))?;
    // The rounds of another run, under this one's name.
    seen(&app, "narrow-tasks", &[(1, tried())])?;
    let other = "runs/narrow-tasks.seen.jsonl";
    wall::put(&app, &path, &wall::text(&app, other)?)?;
    fs::remove_file(app.join(other)).map_err(|error| error.to_string())?;
    unseen("a round is of the run `narrow-tasks`")?;
    // Its own rounds, of an attempt that is over.
    seen(&app, RUN, &[(2, tried())])?;
    unseen("has no round of the attempt 1")?;
    // Its own name and attempt, on another tree.
    let mut chain = Chain::<Observation>::read(&kept).map_err(|error| error.to_string())?;
    let (_, mut round) = chain.events().first().cloned().ok_or("no round was kept")?;
    round.tree = "sha256:another".to_owned();
    chain = Chain::default();
    let line = chain.add(AT, round).map_err(|error| error.to_string())?;
    wall::put(&app, &path, &format!("{line}\n"))?;
    unseen("for the tree sha256:another")?;
    if support::tree(&app.join("docs"))? != docs {
        return Err("a refusal must leave each file of `docs/` as it was".to_owned());
    }
    wall::put(&app, &path, &kept)?;
    support::done(&app, &["wiki", "revise", "--check"]).map(|_| ())
}

/// The commit that `app` is at.
fn head(app: &Path) -> Result<String, String> {
    let output = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(app)
        .output()
        .map_err(|error| error.to_string())?;
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

/// A change of what the tests saw.
type Change = fn(&mut Vec<Tried>);

/// What the tests saw, changed, and why a revision does not rest on it.
const ROUNDS: [(Change, &str); 5] = [
    // All of it in a run that failed, and less in the one that then passed.
    (
        |tried| {
            if let Some(one) = tried.first_mut() {
                let failed = format!(
                    "a run ended as `failed`, after `{}`",
                    one.steps.join("`, `")
                );
                one.steps.remove(1);
                one.steps.insert(0, failed);
            }
        },
        "did not do its steps in the order",
    ),
    (
        |tried| {
            tried.pop();
        },
        "the tests did not try `send-digest/send-digest`",
    ),
    (
        |tried| {
            if let Some(one) = tried.first_mut() {
                one.steps.swap(1, 2);
            }
        },
        "did not do its steps in the order",
    ),
    (
        |tried| {
            if let Some(one) = tried.first_mut() {
                one.steps.remove(1);
            }
        },
        "did not do its steps in the order",
    ),
    (
        |tried| {
            if let Some(one) = tried.first_mut() {
                one.held = false;
            }
        },
        "no run that stands passed",
    ),
];

#[test]
fn a_round_that_shows_less_makes_no_revision() -> Result<(), String> {
    let app = tested("guide-rounds")?;
    for (change, why) in ROUNDS {
        let mut tried = tried();
        change(&mut tried);
        let line = seen(&app, RUN, &[(1, tried)])?;
        passed(&app, RUN, &wall::WHOLE, &line)?;
        support::refused(&app, &["wiki", "revise"], &[why])?;
    }
    // A case that no step has: the spec was tried as it is, and never posts the value.
    support::edit(&app, SPECS[0], "[5, 6]", "[5]")?;
    wall::save(&app, "one value less")?;
    let line = seen(&app, RUN, &[(1, tried())])?;
    passed(&app, RUN, &wall::WHOLE, &line)?;
    support::refused(&app, &["wiki", "revise"], &["has 6, which the cases"])
}

/// A text of a file and what takes its place; none when the file goes.
type Edit = Option<(&'static str, &'static str)>;

/// An edit of a file, with what `wiki revise --check` then says.
const EDITS: [(&str, Edit, &str); 11] = [
    (
        "entities/chore.entity.toml",
        Some(("max = 5", "max = 4")),
        "`entity:Chore/priority` says otherwise now",
    ),
    (
        "product/rules/priority-is-bounded.toml",
        Some(("name = ", "# Moved.\nname = ")),
        "`rule:priority-is-bounded` says otherwise now",
    ),
    (
        "product/rules/priority-is-bounded.toml",
        Some(("/from-the-list", "/from-the-top")),
        "missing `capability:finish-task/from-the-top`",
    ),
    (
        REVISION,
        Some(("whole number", "number")),
        "stale docs/wiki/revision.jsonl",
    ),
    ("docs/wiki/rules.md", None, "missing docs/wiki/rules.md"),
    (GUIDE, None, "missing docs/guides/task_guide.md"),
    (
        GUIDE,
        Some(("1. delete it", "1. finish it")),
        "the region of `finish-task` was edited",
    ),
    (
        GUIDE,
        Some((
            "example finish-task/from-the-list",
            "example finish-task/from-nowhere",
        )),
        "it shows `finish-task/from-nowhere`, and the product has no such scenario",
    ),
    (
        GUIDE,
        Some(("guide finish-task", "guide end-task")),
        "the guide's spec does not name what this region tells",
    ),
    (
        "guides/task_guide.guide.toml",
        None,
        "orphan docs/guides/task_guide.md",
    ),
    (
        "guides/task_guide.guide.toml",
        Some(("\"finish-task\"", "\"send-digest\"")),
        "lost: a guide told `finish-task` to its user",
    ),
];

#[test]
fn each_damage_is_refused_by_name() -> Result<(), String> {
    let app = tested("guide-damage")?;
    support::done(&app, &["wiki", "revise"])?;
    wall::save(&app, "the revision")?;
    for (path, edit, why) in EDITS {
        let before = wall::text(&app, path)?;
        match edit {
            Some((from, to)) => support::edit(&app, path, from, to)?,
            None => fs::remove_file(app.join(path)).map_err(|error| error.to_string())?,
        }
        damaged(&app, why).map_err(|error| format!("{path}: {error}"))?;
        wall::put(&app, path, &before)?;
    }
    // Both the spec and its page: no guide tells the capability to that reader any more.
    let spec = "guides/task_guide.guide.toml";
    let (kept, page) = (wall::text(&app, spec)?, wall::text(&app, GUIDE)?);
    for path in [spec, GUIDE] {
        fs::remove_file(app.join(path)).map_err(|error| error.to_string())?;
    }
    damaged(&app, "lost: a guide told `finish-task` to its user")?;
    wall::put(&app, spec, &kept)?;
    // An author's words outside the regions are theirs, and stay.
    wall::put(&app, GUIDE, &format!("{page}\nMy own words.\n"))?;
    support::done(&app, &["wiki", "revise"])?;
    if !wall::text(&app, GUIDE)?.ends_with("\nMy own words.\n") {
        return Err("the author's words must stay".to_owned());
    }
    support::done(&app, &["wiki", "revise", "--check"]).map(|_| ())
}

/// Holds `wf pass` in `app` to being held at `phase`: its record's last line is that hold
/// and has each of `kept` and none of `unkept`, and what is said now has each of `said`.
fn holds(
    app: &Path,
    phase: &str,
    kept: &[&str],
    unkept: &[&str],
    said: &[&str],
) -> Result<(), String> {
    let run = support::run(app, &["wf", "pass"])?;
    let now = format!("{}{}", run.stdout, run.stderr);
    let record = wall::text(app, &format!("runs/{RUN}.run.jsonl"))?;
    let last = record.lines().next_back().unwrap_or_default();
    let is_hold = wall::field(last, "event") == "held" && wall::field(last, "phase") == phase;
    let is_kept = kept.iter().all(|one| last.contains(one));
    let is_unkept = unkept.iter().all(|one| !record.contains(one));
    let is_said = said.iter().all(|one| now.contains(one));
    if run.code == Some(1) && is_hold && is_kept && is_unkept && is_said {
        return Ok(());
    }
    Err(format!(
        "`{phase}` must be held by a line with {kept:?} and without {unkept:?}, and say \
         {said:?}; it exited {:?} with {now}\nand kept {last}",
        run.code
    ))
}

#[test]
fn a_held_phase_tells_what_a_guide_lacks_and_keeps_no_draft() -> Result<(), String> {
    let app = tested("guide-phases")?;
    support::done(&app, &["wiki", "revise"])?;
    wall::save(&app, "the revision")?;
    let base = head(&app)?;
    let spec = "guides/task_guide.guide.toml";
    support::edit(&app, spec, "is finished", "is done with")?;
    wall::save(&app, "the guide is of something else")?;
    let line = seen(&app, RUN, &[(1, tried())])?;
    let page = wall::text(&app, GUIDE)?;
    let at = |text: &str, wanted: &str| {
        let nth = text.lines().position(|line| line.starts_with(wanted));
        nth.map(|nth| format!("{GUIDE}:{}", nth.saturating_add(1)))
            .ok_or_else(|| format!("{GUIDE} must have a line `{wanted}`: {text}"))
    };
    let heading = "Who this is for";
    let capability = "product/capabilities/finish-task.toml";
    for (phase, before) in [
        ("document", &["plan", "code", "test"][..]),
        ("complete", &["plan", "code", "test", "document"]),
    ] {
        wall::put(&app, GUIDE, &page)?;
        passed_from(&app, &base, RUN, before, &line)?;
        // The author's section explains a file that is another now.
        let owed = format!("{}: new words for {spec}", at(&page, "## Who this is for")?);
        holds(&app, phase, &[&owed], &[heading], &[heading, spec])?;
        let words = format!("For whoever is done with a task, at {phase}.");
        support::edit(
            &app,
            GUIDE,
            "Say here who",
            &format!("{words} Say here who"),
        )?;
        support::done(&app, &["wiki", "record", GUIDE])?;
        support::done(&app, &["wiki", "revise"])?;
        let mended = wall::text(&app, GUIDE)?;
        let example = at(&mended, "<!-- example finish-task/from-the-list ")?;
        // An example of what never was: its name is a draft's.
        support::edit(
            &app,
            GUIDE,
            "example finish-task/from-the-list",
            "example finish-task/from-nowhere",
        )?;
        holds(
            &app,
            phase,
            &[
                "was edited",
                &format!("{example}: it shows a scenario that neither the product nor"),
            ],
            &["from-nowhere"],
            &["it shows `finish-task/from-nowhere`, and the product has no such scenario"],
        )?;
        wall::put(&app, GUIDE, &mended)?;
        // A region of another name, which is a draft's too.
        support::edit(&app, GUIDE, "guide finish-task", "guide end-a-task")?;
        holds(
            &app,
            phase,
            &["does not name what this region tells"],
            &["end-a-task"],
            &[],
        )?;
        wall::put(&app, GUIDE, &mended)?;
        // An example whose scenario left the product.
        let kept = wall::text(&app, capability)?;
        support::edit(
            &app,
            capability,
            "id = \"from-the-list\"",
            "id = \"from-the-page\"",
        )?;
        let gone = format!(
            "{example}: it shows `finish-task/from-the-list`, which the product has no more"
        );
        holds(&app, phase, &["not as code passed", &gone], &[], &[&gone])?;
        // A product that does not parse: its guides cannot be judged, and the hold stands.
        wall::put(&app, capability, &format!("{kept}a-draft-word = 1\n"))?;
        holds(
            &app,
            phase,
            &["not as code passed"],
            &["a-draft-word"],
            &["were not looked at", "a-draft-word"],
        )?;
        wall::put(&app, capability, &kept)?;
    }
    Ok(())
}

#[test]
fn a_commit_of_prose_keeps_the_revision_and_the_guides() -> Result<(), String> {
    let app = tested("guide-wall")?;
    support::done(&app, &["wiki", "revise"])?;
    wall::save(&app, "the revision")?;
    wall::answers(&app, Ok("changes nothing of the app"))?;
    let damages: [(&[&str], &str); 4] = [
        (&[REVISION], "missing docs/wiki/revision.jsonl"),
        (
            &[REVISION, "docs/wiki/rules.md", GUIDE, OPERATING],
            "missing docs/guides/",
        ),
        (&[GUIDE], "missing docs/guides/task_guide.md"),
        (&["docs/wiki/rules.md"], "missing docs/wiki/rules.md"),
    ];
    for (paths, why) in damages {
        for path in paths {
            fs::remove_file(app.join(path)).map_err(|error| error.to_string())?;
        }
        wall::save(&app, "less prose")?;
        wall::answers(&app, Err(why))?;
        workflow::git(&app, &["reset", "--quiet", "--hard", "HEAD~1"])?;
    }
    support::edit(&app, GUIDE, "1. delete it", "1. finish it")?;
    wall::save(&app, "an edited region")?;
    wall::answers(&app, Err("was edited"))?;
    workflow::git(&app, &["reset", "--quiet", "--hard", "HEAD~1"])?;
    support::edit(&app, GUIDE, "Say here who", "This is for whoever")?;
    wall::save(&app, "the author's words")?;
    wall::answers(&app, Ok("changes nothing of the app"))
}

#[test]
fn a_guide_is_of_the_products_own() -> Result<(), String> {
    let app = workflow::committed("guide-refused")?;
    let make = |reader: &str, capability: &str, why: &str| {
        let arguments = [
            "make:guide",
            "TaskGuide",
            "--for",
            reader,
            "--about",
            "How a task is finished.",
            "--capability",
            capability,
        ];
        support::refused(&app, &arguments, &[why])
    };
    make("robot", "finish-task", "is no reader of a guide")?;
    make("user", "start-task", "`start-task` is no capability")
}

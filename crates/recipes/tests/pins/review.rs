//! `ignibyte wf review`: a decision stands for the one state it was asked of, what stands
//! beside a record is held in every commit, and an agent decides nothing.
//!
//! The runs are written as the engine writes them, up to their documents: the phases
//! before build the app, so `bin/new-app.sh` works a whole one.

use std::fs;
use std::path::Path;
use std::path::PathBuf;

use crate::guard;
use crate::support;
use crate::wall;
use crate::workflow;

/// The reviews of the run.
const REVIEWS: &str = "runs/clear-the-list.review.jsonl";

/// What the run's tests saw.
const SEEN: &str = "runs/clear-the-list.seen.jsonl";

/// Every phase but the last.
const DOCUMENTED: [&str; 4] = ["plan", "code", "test", "document"];

/// An app named `name` whose run's documents passed.
fn documented(name: &str) -> Result<PathBuf, String> {
    let app = workflow::committed(name)?;
    let record = wall::planned_in(&app, |app| wall::put(app, "docs/list.md", "The list.\n"))?;
    support::edit(&app, wall::SPEC, "state = \"done\"", "state = \"open\"")?;
    wall::put(&app, workflow::RECORD, &wall::told(&record, &DOCUMENTED))?;
    Ok(app)
}

/// Writes the page that explains what the run changed in `app`, which says `words`.
fn told(app: &Path, words: &str) -> Result<(), String> {
    let page = "docs/list.md";
    let marker = "<!-- explains\nproduct/product.toml\n-->";
    wall::put(app, page, &format!("# The list\n\n{marker}\n\n{words}\n"))?;
    support::done(app, &["wiki", "record", page]).map(|_| ())
}

/// Asks for a review in `app`, and answers its name.
fn asked(app: &Path) -> Result<String, String> {
    let said = support::done(app, &["wf", "review", "ask"])?.stdout;
    let name = said
        .lines()
        .next()
        .and_then(|line| line.split(' ').next_back());
    name.filter(|name| name.starts_with("sha256:"))
        .map(str::to_owned)
        .ok_or_else(|| format!("the request must be named: {said}"))
}

/// The words of a decision on `request`.
fn words<'word>(word: &'word str, request: &'word str) -> [&'word str; 9] {
    [
        "wf",
        "review",
        word,
        request,
        "--by",
        "a reader",
        "--because",
        "it was read",
        "--scripted",
    ]
}

/// Holds a decision on `request` in `app` to being refused for `why`, with no line kept.
fn undecided(app: &Path, request: &str, why: &str) -> Result<(), String> {
    support::refused(app, &words("accept", request), &[why])
}

#[test]
fn a_decision_stands_for_the_state_it_was_asked_of() -> Result<(), String> {
    let app = documented("review-stands")?;
    told(&app, "A finished task leaves the list.")?;
    let nobody = format!("sha256:{}", "0".repeat(64));
    undecided(&app, &nobody, "is no request")?;
    let first = asked(&app)?;
    support::refused(&app, &["wf", "review", "ask"], &["waits"])?;
    workflow::held(&app, &["wf", "pass"], "was not decided")?;
    // The pages are part of what is looked at, and the app's tree has none of them.
    told(
        &app,
        "Whoever finishes a task sees it leave the list at once.",
    )?;
    undecided(&app, &first, "is stale")?;
    let second = asked(&app)?;
    undecided(&app, &first, "is stale")?;
    let mut blank = words("accept", &second);
    if let Some(because) = blank.get_mut(7) {
        *because = " ";
    }
    support::refused(&app, &blank, &["say"])?;
    let said = support::done(&app, &words("refuse", &second))?.stdout;
    if !said.contains("not that anybody looked") {
        return Err(format!("a script's decision must be told as one: {said}"));
    }
    undecided(&app, &second, "is stale")?;
    workflow::held(&app, &["wf", "pass"], "refused it")?;
    let third = asked(&app)?;
    support::done(&app, &["wf", "reopen", "code", "--because", "a sentence"])?;
    undecided(&app, &third, "is stale")?;
    support::refused(
        &app,
        &["wf", "review", "ask"],
        &["the documents passed on", "`code`"],
    )?;
    // Back where it was, to the byte: the request is still of the attempt before.
    let record = wall::text(&app, workflow::RECORD)?;
    let (tree, promise) = (
        wall::field(&record, "tree"),
        wall::field(&record, "promise"),
    );
    let begun = format!(
        "\"event\":\"begun\",\"run\":\"{}\",\"base\":\"{}\"",
        workflow::NAME,
        wall::field(&record, "base")
    );
    let reopened = "\"event\":\"reopened\",\"phase\":\"code\",\"because\":\"a sentence\"";
    let passed = |phase: &str| workflow::passed(phase, &tree, &promise);
    let events = [
        begun,
        passed("plan"),
        passed("code"),
        passed("test"),
        passed("document"),
        reopened.to_owned(),
        passed("code"),
        passed("test"),
        passed("document"),
    ];
    let events: Vec<&str> = events.iter().map(String::as_str).collect();
    wall::put(&app, workflow::RECORD, &workflow::forged(&events))?;
    undecided(&app, &third, "is stale")?;
    workflow::held(&app, &["wf", "pass"], "the last review is stale")?;
    let fourth = asked(&app)?;
    support::done(&app, &words("accept", &fourth))?;
    workflow::says(&app, "accepted by a script")?;
    // A run that went on takes no decision, and neither does a file that was edited.
    let reviews = wall::text(&app, REVIEWS)?;
    wall::put(&app, REVIEWS, &reviews.replacen("a reader", "a writer", 1))?;
    workflow::held(&app, &["wf", "pass"], "is not a run's reviews")
}

#[test]
fn a_commit_is_held_to_its_review_and_its_tests() -> Result<(), String> {
    let app = documented("review-wall")?;
    let request = asked(&app)?;
    support::done(&app, &words("accept", &request))?;
    support::edit(&app, wall::SPEC, "state = \"open\"", "state = \"done\"")?;
    let record = wall::text(&app, workflow::RECORD)?;
    // Completed, and it does not name the acceptance.
    wall::put(&app, workflow::RECORD, &wall::told(&record, &wall::WHOLE))?;
    wall::save(&app, "the change")?;
    wall::answers(&app, Err("has not the review"))?;
    let reviews = wall::text(&app, REVIEWS)?;
    let last = reviews.lines().next_back().unwrap_or_default();
    let line = wall::field(last, "hash");
    let complete = workflow::passed(
        "complete",
        &wall::field(&record, "tree"),
        &wall::field(&record, "promise"),
    )
    .replacen(
        "\"proofs\":[",
        &format!("\"proofs\":[\"review:{line}\","),
        1,
    )
    .replace(",]", "]");
    let begun = format!(
        "\"event\":\"begun\",\"run\":\"{}\",\"base\":\"{}\"",
        workflow::NAME,
        wall::field(&record, "base")
    );
    let mut events = vec![begun];
    events.extend(DOCUMENTED.map(|phase| {
        workflow::passed(
            phase,
            &wall::field(&record, "tree"),
            &wall::field(&record, "promise"),
        )
    }));
    events.push(complete);
    let events: Vec<&str> = events.iter().map(String::as_str).collect();
    let whole = workflow::forged(&events);
    wall::put(&app, workflow::RECORD, &whole)?;
    workflow::git(&app, &["add", "--all"])?;
    let amend = ["commit", "--quiet", "--amend", "--message", "the change"];
    workflow::git(&app, &amend)?;
    wall::answers(&app, Ok("complete"))?;
    // A page that nobody looked at.
    wall::put(&app, "docs/list.md", "The list, and more.\n")?;
    workflow::git(&app, &["add", "--all"])?;
    workflow::git(&app, &amend)?;
    wall::answers(&app, Err("the last review is stale"))?;
    wall::put(&app, "docs/list.md", "The list.\n")?;
    // No reviews at all.
    fs::remove_file(app.join(REVIEWS)).map_err(|error| error.to_string())?;
    workflow::git(&app, &["add", "--all"])?;
    workflow::git(&app, &amend)?;
    wall::answers(&app, Err("has not the review"))?;
    wall::put(&app, REVIEWS, &reviews)?;
    // Tests that the pass does not name.
    wall::put(&app, SEEN, "{}\n")?;
    workflow::git(&app, &["add", "--all"])?;
    workflow::git(&app, &amend)?;
    wall::answers(&app, Err("seen.jsonl"))
}

#[test]
fn an_agent_decides_no_review() -> Result<(), String> {
    let app = workflow::committed("review-agent")?;
    let commands = [
        (
            "ignibyte wf review accept sha256:0 --by me --because ok",
            true,
        ),
        ("cd . && 'ignibyte' wf review refuse sha256:0 --by me", true),
        ("bash -c 'ignibyte wf review accept sha256:0'", true),
        ("ignibyte wf review ask", false),
        (
            "echo 'ignibyte wf review accept is not for an agent'",
            false,
        ),
    ];
    for (command, is_refused) in commands {
        let sent = guard::bash(&app, command);
        let wanted = is_refused.then_some("never by the agent");
        guard::answers(&app, &sent, wanted)?;
    }
    Ok(())
}

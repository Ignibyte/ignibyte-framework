//! The pages of a commit are held to its files, by the wall for one that was
//! made and by the guard for one that is about to be. Both read git's trees:
//! what is on disk mends neither.

use std::fs;
use std::path::Path;
use std::path::PathBuf;

use crate::explain;
use crate::explain::DESK;
use crate::explain::HOLD;
use crate::explain::HOLDS;
use crate::guard;
use crate::support;
use crate::wall;
use crate::wall::SPEC;
use crate::wall::put;
use crate::wall::text;
use crate::workflow;
use crate::workflow::RECORD;

/// What the wall says of the run's commit.
const HELD: &str = "is the run `clear-the-list`, complete";

/// What is said of a page that is behind its file.
const BEHIND: &str = "its pages of `docs/` are not of its files";

/// The proofs of a pass that held the pages, and asks for the file.
const PROOFS: &str = "\"check:generated\",\"check:wiki\",\"wiki:owes src/services/hold.rs\"";

/// Completes the run of `app` by hand, on its files as they are, each phase
/// after plan with `proofs`. What the engine kept of its pages stays.
pub(crate) fn complete(app: &Path, proofs: &str) -> Result<(), String> {
    let record = text(app, RECORD)?;
    let tree = wall::digest_of(app)?;
    let kept = record.lines().filter_map(|line| {
        let (_, event) = line.split_once("Z\",")?;
        event
            .starts_with("\"event\":\"explained\"")
            .then(|| event.split_once(",\"previous\":"))?
            .map(|(event, _)| event.to_owned())
    });
    let pass = |phase: &str| {
        workflow::passed(phase, &tree, &wall::field(&record, "promise"))
            .replace("\"proofs\":[]", &format!("\"proofs\":[{proofs}]"))
    };
    let mut events = vec![
        format!(
            "\"event\":\"begun\",\"run\":\"{}\",\"base\":\"{}\"",
            workflow::NAME,
            wall::field(&record, "base")
        ),
        pass("plan"),
    ];
    events.extend(kept);
    events.extend(["code", "test", "document", "complete"].map(pass));
    let events: Vec<&str> = events.iter().map(String::as_str).collect();
    put(app, RECORD, &workflow::forged(&events))?;
    support::edit(app, SPEC, "state = \"open\"", "state = \"done\"")
}

/// An app named `name` whose run made a hold last 24 hours and says so in both
/// pages, complete and not committed.
fn changed(name: &str) -> Result<PathBuf, String> {
    let app = explain::coding(name)?;
    explain::hold(&app, "24")?;
    explain::mend(&app, "48", "24")?;
    complete(&app, PROOFS)?;
    Ok(app)
}

/// Holds the guard's answer to `git commit` and the wall's to that commit to
/// the same: refused with `Some` words, or taken. The commit is undone.
fn both(app: &Path, wanted: Option<&str>) -> Result<(), String> {
    let index = fs::read(app.join(".git/index")).map_err(|error| error.to_string())?;
    guard::answers(app, &guard::bash(app, "git commit -m x"), wanted)?;
    if fs::read(app.join(".git/index")).map_err(|error| error.to_string())? != index {
        return Err("the guard must leave what is staged as it is".to_owned());
    }
    workflow::git(app, &["commit", "--quiet", "--message", "x"])?;
    wall::answers(app, wanted.map_or(Ok(""), Err))?;
    workflow::git(app, &["reset", "--quiet", "--soft", "HEAD~1"])
}

#[test]
fn what_is_staged_is_judged_and_not_what_is_on_disk() -> Result<(), String> {
    let app = changed("held-staged")?;
    let mended = text(&app, HOLDS)?;
    let behind = mended.replace("for 24 hours", "for 48 hours");
    let stage = |paths: &[&str]| workflow::git(&app, &[&["add"], paths].concat());

    // Mended on disk, and staged as it was before.
    put(&app, HOLDS, &behind)?;
    stage(&["--all"])?;
    put(&app, HOLDS, &mended)?;
    both(&app, Some(BEHIND))?;
    // Staged as it was mended, and stale on disk.
    stage(&["--all"])?;
    put(&app, HOLDS, &behind)?;
    both(&app, None)?;
    put(&app, HOLDS, &mended)?;

    // A part of it: with no page, with one of two, with no record, no source.
    workflow::git(&app, &["reset", "--quiet"])?;
    stage(&["src", "runs", "specs"])?;
    both(&app, Some(BEHIND))?;
    stage(&[HOLDS])?;
    both(&app, Some("docs/desk.md:3"))?;
    stage(&[DESK])?;
    both(&app, None)?;
    workflow::git(&app, &["reset", "--quiet"])?;
    stage(&["src", "docs"])?;
    both(&app, Some("no completed run made it what it is"))?;
    workflow::git(&app, &["reset", "--quiet"])?;
    stage(&["docs"])?;
    both(&app, Some(BEHIND))?;

    // The repair is a page git does not hold yet.
    fs::rename(app.join(DESK), app.join("docs/front.md")).map_err(|error| error.to_string())?;
    workflow::git(&app, &["reset", "--quiet"])?;
    stage(&["src", "runs", "specs", HOLDS, DESK])?;
    both(&app, Some("lost docs/desk.md:3"))?;
    stage(&["docs/front.md"])?;
    both(&app, None)
}

#[test]
fn a_commit_that_is_not_what_is_staged_is_refused() -> Result<(), String> {
    let app = changed("held-unsure")?;
    workflow::git(&app, &["add", "--all"])?;
    let unsure = "cannot be told before it runs";
    for command in [
        "git commit -a -m x",
        "git commit -am x",
        "git commit --all -m x",
        "git commit -qam x",
        "git commit -m x docs/holds.md",
        "git commit -m x -- docs/holds.md",
        "git commit -m x -o docs/holds.md",
        "git commit > log.txt -m x docs/holds.md",
        "git commit --include -m x docs/holds.md",
        "git commit -p -m x",
        "git commit --amend --no-edit",
        "git commit --pathspec-from-file=list -m x",
        "git add --all && git commit -m x",
        "git add docs; git commit -m x",
        "git reset -q; git commit -m x",
        "bash -c 'git add -A; git commit -m x'",
        "git commit -m \"$(git rm -q docs/desk.md)\"",
        "GIT_INDEX_FILE=other git commit -m x",
        "git --work-tree=../other commit -m x",
        "bash <<EOF\ngit add -A\ngit commit -m x\nEOF",
        "cat <<EOF\n$(git add -A)\nEOF\ngit commit -m x",
    ] {
        guard::answers(&app, &guard::bash(&app, command), Some(unsure))?;
    }
    for command in [
        "git commit -m x",
        "git commit -qm 'x y' 2>&1 | tail -n 3",
        "git commit --quiet --message=x",
        "git commit -mx --signoff > /dev/null 2>&1",
        "git status --short; git diff --cached; git commit -F message.txt",
        "git commit -F - <<'EOF'\nRun git add first\n\ngit commit -a is refused\nEOF",
        "git commit -m \"$(cat <<'EOF'\nStage with\ngit add -A\nEOF\n)\"",
    ] {
        guard::answers(&app, &guard::bash(&app, command), None)?;
    }
    Ok(())
}

#[test]
fn an_app_that_took_its_pages_up_does_not_let_them_go() -> Result<(), String> {
    let app = explain::adopted("held-adopted")?;
    let markers = |app: &Path, page: &str| -> Result<(), String> {
        let page_text = text(app, page)?;
        let (before, rest) = page_text.split_once("<!--").ok_or("a marker")?;
        let (_, after) = rest.split_once("-->").ok_or("its end")?;
        put(app, page, &format!("{before}{after}"))
    };
    // A document alone: one section let go, then all of them.
    markers(&app, "docs/desks.md")?;
    workflow::git(&app, &["add", "--all"])?;
    both(&app, Some("lost docs/desks.md:1"))?;
    for page in [HOLDS, DESK] {
        markers(&app, page)?;
    }
    workflow::git(&app, &["add", "--all"])?;
    both(&app, Some("lost docs/holds.md:3"))?;
    fs::remove_dir_all(app.join("docs")).map_err(|error| error.to_string())?;
    workflow::git(&app, &["add", "--all"])?;
    both(&app, Some("lost docs/desks.md:1"))?;
    workflow::git(&app, &["reset", "--quiet", "--hard"])?;

    // One of two sections of a file may go while the file is as it was.
    fs::remove_file(app.join(DESK)).map_err(|error| error.to_string())?;
    workflow::git(&app, &["add", "--all"])?;
    both(&app, None)?;
    workflow::git(&app, &["reset", "--quiet", "--hard"])?;

    // A run made by an `ignibyte` that does not hold pages.
    let app = explain::coding("held-unheld")?;
    explain::hold(&app, "24")?;
    complete(&app, "\"check:generated\"")?;
    workflow::git(&app, &["add", "--all"])?;
    both(&app, Some("an older `ignibyte` made it"))?;

    // A page of a run that held them, after it: the file is owed one still.
    let app = workflow::committed("held-first")?;
    support::done(&app, &["wf", "start", workflow::NAME])?;
    workflow::spec(&app)?;
    support::done(&app, &["wf", "pass"])?;
    explain::hold(&app, "48")?;
    complete(&app, PROOFS)?;
    workflow::git(&app, &["add", "--all"])?;
    both(&app, Some("bare src/services/hold.rs"))?;
    put(
        &app,
        HOLDS,
        &format!("# Holds\n\n<!-- explains {HOLD} -->\n\nIt lasts 48 hours.\n"),
    )?;
    support::done(&app, &["wiki", "record", HOLDS])?;
    wall::save(&app, "the first run")?;
    wall::answers(&app, Ok(HELD))
}

#[test]
fn words_seen_beside_other_bytes_do_not_ship() -> Result<(), String> {
    // 48, 24, 12: the run's record says that the words for 24 were for 24.
    let app = explain::coding("held-older-words")?;
    explain::hold(&app, "24")?;
    explain::mend(&app, "48", "24")?;
    explain::hold(&app, "12")?;
    let page = |hash: &str, app: &Path| -> Result<(), String> {
        for page in [HOLDS, DESK] {
            let old = text(app, page)?;
            let before = old
                .split_once("hold.rs git:")
                .and_then(|(_, rest)| rest.split_whitespace().next())
                .ok_or("a hash")?
                .to_owned();
            put(app, page, &old.replace(&before, hash))?;
        }
        Ok(())
    };
    page(&explain::hash(&app, HOLD)?, &app)?;
    complete(&app, PROOFS)?;
    workflow::git(&app, &["add", "--all"])?;
    both(&app, Some(BEHIND))
}

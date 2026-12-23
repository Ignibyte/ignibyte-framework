//! `ignibyte wiki`: a section of `docs/` is owed new words for each file it
//! names that changed. Each way past it that anyone thought of is planted here
//! beside the update that is taken.

use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::process::Stdio;

use crate::support;
use crate::wall;
use crate::wall::put;
use crate::wall::text;
use crate::workflow;

/// The file the pages explain.
pub(crate) const HOLD: &str = "src/services/hold.rs";

/// The page the cases change.
pub(crate) const HOLDS: &str = "docs/holds.md";

/// The other page that explains it.
pub(crate) const DESK: &str = "docs/desk.md";

/// A page of another file.
const DESKS: &str = "docs/desks.md";

/// What the two are told for: a page's place, as a line has it.
const OWED: [&str; 2] = [
    "docs/desk.md:3 \"What the desk sees\"",
    "docs/holds.md:3 \"How long a hold lasts\"",
];

/// The page the cases change, before its hashes are recorded.
const PAGE: &str = "# Holds

## How long a hold lasts

<!-- explains
src/services/hold.rs
-->

A held vehicle is kept for 48 hours, and *no* longer. The expiry job then returns it to
stock, as [the desk](desk.md) sees.

It holds for each kind of vehicle:

- A new one
- A used one

## The digest

It goes out at night.
";

/// Writes the service that says a hold lasts `hours`.
pub(crate) fn hold(app: &Path, hours: &str) -> Result<(), String> {
    put(
        app,
        HOLD,
        &format!("/// In hours.\npub const HOLD: i64 = {hours};\n"),
    )
}

/// A scratch app named `name` whose pages explain two of its files, the hashes
/// recorded, all of it committed.
pub(crate) fn adopted(name: &str) -> Result<PathBuf, String> {
    let app = workflow::committed(name)?;
    hold(&app, "48")?;
    put(&app, "src/services/desk.rs", "pub const DESKS: i64 = 3;\n")?;
    put(&app, HOLDS, PAGE)?;
    put(
        &app,
        DESK,
        "# Desk\n\n## What the desk sees\n\n<!-- explains\nsrc/services/hold.rs\n-->\n\nThe desk \
         sees each vehicle that is held for 48 hours.\n",
    )?;
    put(
        &app,
        DESKS,
        "# Desks\n\n<!-- explains src/services/desk.rs -->\n\nThere are three desks.\n",
    )?;
    support::done(&app, &["wiki", "record", HOLDS, DESK, DESKS])?;
    support::done(&app, &["wiki", "check"])?;
    wall::save(&app, "its pages")?;
    Ok(app)
}

/// The same, with a run at `code`.
pub(crate) fn coding(name: &str) -> Result<PathBuf, String> {
    let app = adopted(name)?;
    support::done(&app, &["wf", "start", workflow::NAME])?;
    workflow::spec(&app)?;
    support::done(&app, &["wf", "pass"])?;
    Ok(app)
}

/// Holds `wiki check` in `app` to naming each of `wanted` and none of
/// `others`; to passing, when nothing is wanted.
fn owes(app: &Path, wanted: &[&str], others: &[&str]) -> Result<(), String> {
    let run = support::run(app, &["wiki", "check"])?;
    let code = i32::from(!wanted.is_empty());
    let is_right = run.code == Some(code)
        && wanted.iter().all(|want| run.stderr.contains(want))
        && !others.iter().any(|other| run.stderr.contains(other));
    if is_right {
        Ok(())
    } else {
        Err(format!(
            "`wiki check` must exit {code}, naming {wanted:?} and not {others:?}; it exited {:?}: {}",
            run.code, run.stderr
        ))
    }
}

/// Says `hours` in both pages, in place of `before`, and records them.
pub(crate) fn mend(app: &Path, before: &str, hours: &str) -> Result<(), String> {
    for page in [HOLDS, DESK] {
        support::edit(
            app,
            page,
            &format!("for {before} hours"),
            &format!("for {hours} hours"),
        )?;
    }
    support::done(app, &["wiki", "record", HOLDS, DESK]).map(|_| ())
}

#[test]
fn each_section_of_a_changed_file_is_owed_new_words() -> Result<(), String> {
    let app = coding("explain-owed")?;
    let time = Command::new("touch")
        .arg(app.join(HOLD))
        .status()
        .map_err(|error| error.to_string())?;
    if !time.success() {
        return Err("touch must run".to_owned());
    }
    owes(&app, &[], &[])?;
    hold(&app, "24")?;
    owes(&app, &OWED, &[DESKS])?;
    hold(&app, "48")?;
    owes(&app, &[], &[])?;

    // 48, 24, 12: the words for 24 are no words for 12, and nor are the first.
    hold(&app, "24")?;
    mend(&app, "48", "24")?;
    owes(&app, &[], &[])?;
    hold(&app, "12")?;
    owes(&app, &OWED, &[DESKS])?;
    workflow::held(&app, &["wiki", "record", HOLDS], "no update")?;
    support::edit(&app, HOLDS, "for 24 hours", "for 48 hours")?;
    workflow::held(&app, &["wiki", "record", HOLDS], "no update")?;
    support::edit(&app, HOLDS, "for 48 hours", "for 24 hours")?;
    mend(&app, "24", "12")?;
    owes(&app, &[], &[])?;

    // Put back to what it was, with words for what it was not.
    hold(&app, "48")?;
    owes(&app, &OWED, &[])?;
    support::edit(&app, HOLDS, "for 12 hours", "for 48 hours")?;
    support::done(&app, &["wiki", "record", HOLDS])?;
    owes(&app, &OWED[..1], &OWED[1..])
}

#[test]
fn nothing_but_new_words_is_an_update() -> Result<(), String> {
    let app = coding("explain-nothing")?;
    let recorded = text(&app, HOLDS)?;
    hold(&app, "24")?;
    let now = hash(&app, HOLD)?;
    let marker = recorded
        .split_once("<!--")
        .and_then(|(_, rest)| rest.split_once("-->"))
        .map(|(marker, _)| format!("<!--{marker}-->\n"))
        .ok_or("the page must have a marker")?;
    let unmarked = recorded.replace(&marker, "");
    let before = recorded
        .split_once("git:")
        .and_then(|(_, rest)| rest.split_whitespace().next())
        .ok_or("the page must have a hash")?;
    let is = |from: &str, to: &str| recorded.replace(from, to);
    // What was tried, and the page so.
    let cases = [
        ("nothing", recorded.clone()),
        ("the hash by hand", is(before, &now)),
        ("white space", is("48 hours", "48\n   hours")),
        ("a comment", is("A held", "<!-- read again: 24 -->\nA held")),
        ("emphasis", is("48 hours", "**48 hours**")),
        ("emphasis taken out", is("*no*", "no")),
        ("code", is("48 hours", "`48` hours")),
        ("case", is("A held", "A HELD")),
        ("a mark", is("48 hours, and", "48 hours; and")),
        (
            "a sentence cut in two",
            is("48 hours, and", "48 hours. And"),
        ),
        ("a list of a sentence", is("A held", "- A held")),
        (
            "an order",
            is("- A new one\n- A used one", "- A used one\n- A new one"),
        ),
        (
            "a table of a list",
            is(
                "- A new one\n- A used one",
                "| A new one | A used one |\n|---|---|",
            ),
        ),
        ("a link's address", is("desk.md", "https://example.test/24")),
        ("a tag", is("48 hours", "<b>48 hours</b>")),
        (
            "the heading",
            is("How long a hold lasts", "How long a hold lasts now"),
        ),
        (
            "a heading within",
            is("It holds for", "### Kinds\n\nIt holds for"),
        ),
        (
            "the heading as text",
            is("A held", "How long a hold lasts\n\nA held"),
        ),
        (
            "a sentence taken out",
            is(
                " The expiry job then returns it to\nstock, as [the desk](desk.md) sees.",
                "",
            ),
        ),
        ("another section", is("at night", "at 24:00")),
        (
            "a sentence of another page",
            is("It holds for", "There are three desks.\n\nIt holds for"),
        ),
        (
            "the marker lower",
            unmarked.replace(
                "It holds for",
                &format!("### Kinds\n\n{marker}\nIt holds for"),
            ),
        ),
        (
            "the marker at the top",
            unmarked.replace("# Holds\n", &format!("# Holds\n\n{marker}")),
        ),
    ];
    for (what, page) in cases {
        put(&app, HOLDS, &page)?;
        let run = support::run(&app, &["wiki", "record", HOLDS])?;
        let is_owed = support::run(&app, &["wiki", "check"])?
            .stderr
            .contains("docs/holds.md");
        if run.code != Some(1) || text(&app, HOLDS)? != page || !is_owed {
            return Err(format!(
                "{what} is no update, and was taken for one: {}{}",
                run.stdout, run.stderr
            ));
        }
    }
    put(&app, HOLDS, &is("48 hours", "24 hours"))?;
    support::done(&app, &["wiki", "record", HOLDS])?;
    owes(&app, &OWED[..1], &OWED[1..])
}

/// The hash git gives the file `path` of `app`.
pub(crate) fn hash(app: &Path, path: &str) -> Result<String, String> {
    let output = Command::new("git")
        .args(["hash-object", path])
        .current_dir(app)
        .output()
        .map_err(|error| error.to_string())?;
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

/// Holds the run's record in `app` to none of `drafts`, a word of each enough.
fn keeps_none(app: &Path, drafts: &[&str]) -> Result<(), String> {
    let record = text(app, workflow::RECORD)?.to_lowercase();
    let kept: Vec<&&str> = drafts
        .iter()
        .filter(|draft| record.contains(**draft))
        .collect();
    if kept.is_empty() && record.contains("\"event\":\"explained\"") {
        Ok(())
    } else {
        Err(format!("the record keeps {kept:?} of a draft: {record}"))
    }
}

/// Lets the owner write in git's folder of `app`, or lets no one.
fn open(app: &Path, mode: &str) -> Result<(), String> {
    let done = Command::new("chmod")
        .args(["-R", mode, ".git"])
        .current_dir(app)
        .status()
        .map_err(|error| format!("chmod: {error}"))?;
    if done.success() {
        Ok(())
    } else {
        Err(format!("chmod {mode} of .git must work"))
    }
}

/// Works a change of the hold in `app` as an agent does that may write in the
/// app and not in git's folder.
fn work(app: &Path) -> Result<(), String> {
    hold(app, "24")?;
    owes(app, &OWED, &[])?;
    let pass = support::run(app, &["wf", "pass"])?;
    if pass.code != Some(1) || !pass.stderr.contains("docs/holds.md:3: new words for") {
        return Err(format!("the pass must be held: {}", pass.stderr));
    }
    mend(app, "48", "24")?;
    owes(app, &[], &[])?;
    let record = text(app, workflow::RECORD)?;
    if record.contains("\"event\":\"explained\"") {
        Ok(())
    } else {
        Err(format!("what the pages said must be kept: {record}"))
    }
}

#[test]
fn an_agent_that_may_not_write_in_gits_folder_mends_a_page() -> Result<(), String> {
    let app = coding("explain-closed")?;
    open(&app, "a-w")?;
    let worked = work(&app);
    // The folder can then be deleted by the next run.
    open(&app, "u+w")?;
    worked?;
    let status = Command::new("git")
        .args(["status", "--porcelain", "--", "target"])
        .current_dir(&app)
        .output()
        .map_err(|error| format!("git: {error}"))?;
    if status.stdout.is_empty() {
        Ok(())
    } else {
        Err("git must ignore what `ignibyte` writes for itself".to_owned())
    }
}

#[test]
fn a_draft_that_never_ships_is_in_no_record() -> Result<(), String> {
    let app = coding("explain-draft")?;
    let page = text(&app, HOLDS)?;
    let drafts = ["quagmire", "zeppelin", "marzipan", "tamarisk", "obsidian"];
    hold(&app, "24")?;
    let draft = page
        .replace("48 hours", "24 hours, a Quagmire of *zeppelin* hours")
        .replace("at night", "at MARZIPAN o'clock")
        .replace(
            "## The digest",
            "## The tamarisk digest\n\n<!-- explains\nobsidian words\n-->",
        );
    put(&app, HOLDS, &draft)?;
    for arguments in [
        &["wiki", "check"][..],
        &["wf", "pass"],
        &["wiki", "record", HOLDS],
    ] {
        let run = support::run(&app, arguments)?;
        if run.code != Some(1) {
            return Err(format!("`{arguments:?}` must be refused"));
        }
        keeps_none(&app, &drafts)?;
    }
    put(&app, HOLDS, &page)?;
    support::edit(&app, HOLDS, "48 hours", "24 hours")?;
    support::edit(&app, DESK, "48 hours", "24 hours")?;
    support::done(&app, &["wiki", "record", HOLDS, DESK])?;
    keeps_none(&app, &[&drafts[..], &["vehicle", "24 hours"]].concat())?;
    owes(&app, &[], &[])?;

    // The marks are enough to know the words again, once the file changes.
    hold(&app, "12")?;
    let page = text(&app, HOLDS)?;
    let is = |from: &str, to: &str| page.replace(from, to);
    for (what, stale) in [
        ("nothing", page.clone()),
        (
            "a sentence cut in two",
            is("24 hours, and", "24 hours. And"),
        ),
        (
            "a list of a sentence",
            is("24 hours, and", "24 hours\n- and"),
        ),
        (
            "a table of a sentence",
            is("A held vehicle is", "| A held vehicle | is |\n|---|---|\n"),
        ),
        ("two sentences made one", is("longer. The", "longer, the")),
        ("words taken out", is(", and *no* longer", "")),
        (
            "words taken from within",
            is("held vehicle is kept", "held vehicle kept"),
        ),
        (
            "a sentence taken out",
            is("It holds for each kind of vehicle:\n", ""),
        ),
        (
            "a heading within",
            is("It holds for", "### Kinds\n\nIt holds for"),
        ),
        (
            "an order",
            is("- A new one\n- A used one", "- A used one\n- A new one"),
        ),
        (
            "the draft that was seen",
            draft.replace("<!-- explains\nobsidian words\n-->", ""),
        ),
    ] {
        put(&app, HOLDS, &stale)?;
        let run = support::run(&app, &["wiki", "check"])?;
        if run.code != Some(1) || !run.stderr.contains(OWED[1]) {
            return Err(format!(
                "{what} is no update for 12: {}{}",
                run.stdout, run.stderr
            ));
        }
    }
    put(&app, HOLDS, &page)?;
    mend(&app, "24", "12")?;
    owes(&app, &[], &[])
}

#[test]
fn a_page_is_recorded_and_nothing_else_of_it_changes() -> Result<(), String> {
    let app = workflow::committed("explain-recorded")?;
    hold(&app, "48")?;
    put(&app, "src/a file.rs", "// Its name has a space.\n")?;
    let page = |first: &str, second: &str| {
        format!(
            "# A\r\n\r\n<!-- explains\r\n  src/services/hold.rs{first}\r\n\tsrc/a file.rs{second}  \r\n-->\
             \r\n\r\nWords  here.\r\n\r\n## B\n\n<!-- explains src/a file.rs{second} -->\n\n```\n# no \
             heading\n<!-- explains\n```\nNo line's end"
        )
    };
    let old = format!(" git:{}", "0".repeat(40));
    put(&app, "docs/a.md", &page("", &old))?;
    support::done(&app, &["wiki", "record", "docs/a.md"])?;
    let wanted = page(
        &format!(" git:{}", hash(&app, HOLD)?),
        &format!(" git:{}", hash(&app, "src/a file.rs")?),
    );
    let found = text(&app, "docs/a.md")?;
    if found != wanted {
        return Err(format!("the page must be\n{wanted:?}\nand is\n{found:?}"));
    }
    support::done(&app, &["wiki", "record", "./docs/a.md"])?;
    if text(&app, "docs/a.md")? == wanted {
        Ok(())
    } else {
        Err("a page recorded twice must be as it was once".to_owned())
    }
}

#[test]
fn a_marker_that_names_nothing_right_is_told() -> Result<(), String> {
    let app = coding("explain-markers")?;
    put(&app, ".env", "SECRET=drowssap\n")?;
    put(&app, ".gitignore", ".env\n")?;
    let whole = text(&app, HOLDS)?;
    let line = whole
        .lines()
        .find(|line| line.starts_with(HOLD))
        .ok_or("the page must name the file")?;
    for (to, wanted) in [
        (
            format!("{line}\n{line}"),
            "names `src/services/hold.rs` twice",
        ),
        (format!("{HOLD} git:12"), "`git:12` is no hash"),
        (
            format!("{line}\n../secret"),
            "`../secret` is no path in the app",
        ),
        (format!("{line}\n/etc/passwd"), "is no path in the app"),
        (format!("{line}\n.env"), ".env is no file a page explains"),
        (
            format!("{line}\ntests/product/app.ts"),
            "is no file a page explains",
        ),
        (
            format!("{line}\ndocs/desk.md"),
            "is no file a page explains",
        ),
        (
            format!("{line}\nsrc/never.rs"),
            "src/never.rs is not a file of the app's",
        ),
        (format!("{line}\nwas nowhere"), "is not `was <page>"),
        (String::new(), "names no file"),
    ] {
        put(&app, HOLDS, &whole.replace(line, &to))?;
        owes(&app, &["docs/holds.md:", wanted], &["drowssap"])?;
    }
    for (page, wanted) in [
        (whole.replace("-->", ""), "is not closed"),
        (whole.replace("## How", "How"), "names no file"),
        (
            format!("<!-- explains {HOLD} -->\n\n{whole}"),
            "right under its section's heading",
        ),
        (
            whole.replace(
                "It goes",
                &format!("It goes.\n\n<!-- explains {HOLD} -->\n"),
            ),
            "right under its section's heading",
        ),
        (
            format!("{whole}\n## Empty\n\n<!-- explains {HOLD} -->\n"),
            "\"Empty\" says nothing",
        ),
    ] {
        put(&app, HOLDS, &page)?;
        let run = support::run(&app, &["wiki", "check"])?;
        let is_moved = page.contains("\nHow long");
        if run.code != Some(1) && !is_moved {
            return Err(format!("a page must be refused with `{wanted}`:\n{page}"));
        }
        if !is_moved && !run.stderr.contains(wanted) {
            return Err(format!("it must say `{wanted}`: {}", run.stderr));
        }
    }
    put(&app, HOLDS, &whole)?;
    owes(&app, &[], &[])
}

#[test]
fn an_owed_section_is_not_taken_away() -> Result<(), String> {
    let app = coding("explain-lost")?;
    hold(&app, "24")?;
    let desk = text(&app, DESK)?;
    let holds = text(&app, HOLDS)?;
    support::edit(&app, HOLDS, "for 48 hours", "for 24 hours")?;
    support::done(&app, &["wiki", "record", HOLDS])?;
    let mended = text(&app, HOLDS)?;

    // One of two is mended, and the other is deleted, or no longer names it.
    fs::remove_file(app.join(DESK)).map_err(|error| error.to_string())?;
    let lost = "lost docs/desk.md:3 \"What the desk sees\" explained src/services/hold.rs";
    owes(
        &app,
        &[lost, "`was docs/desk.md \"What the desk sees\"`"],
        &[OWED[1]],
    )?;
    put(
        &app,
        DESK,
        "# Desk\n\n## What the desk sees\n\nIt sees each one for 24 hours.\n",
    )?;
    owes(&app, &[lost], &[OWED[1]])?;
    // The section that took its place says so, and has new words of the file.
    fs::remove_file(app.join(DESK)).map_err(|error| error.to_string())?;
    let was = "<!-- explains\nwas docs/desk.md \"What the desk sees\"";
    put(&app, HOLDS, &mended.replacen("<!-- explains", was, 1))?;
    owes(&app, &[], &[])?;
    let line = holds.replacen("<!-- explains", was, 1);
    put(&app, HOLDS, &line)?;
    owes(&app, &[OWED[1]], &[])?;
    put(&app, HOLDS, &mended)?;

    // A page renamed keeps what it owes; mended, it is taken.
    put(&app, "docs/front-desk.md", &desk)?;
    let front = "docs/front-desk.md:3 \"What the desk sees\"";
    owes(&app, &[front], &["lost"])?;
    put(&app, "docs/front-desk.md", &desk.replace("48", "24"))?;
    support::done(&app, &["wiki", "record", "docs/front-desk.md"])?;
    owes(&app, &[], &[])?;

    // A file that is gone lets its section go, and asks the one that stays.
    put(&app, HOLDS, &holds)?;
    put(&app, DESK, &desk)?;
    for path in [HOLD, "docs/front-desk.md", DESK] {
        fs::remove_file(app.join(path)).map_err(|error| error.to_string())?;
    }
    owes(
        &app,
        &["src/services/hold.rs is not a file of the app's"],
        &["lost"],
    )?;
    let line = holds
        .lines()
        .find(|line| line.starts_with(HOLD))
        .ok_or("the page must name the file")?;
    // Moved: the new file, under the old words, then under new ones.
    put(&app, "src/services/keep.rs", "pub const KEEP: i64 = 24;\n")?;
    let moved = holds.replace(line, "src/services/keep.rs");
    put(&app, HOLDS, &moved)?;
    owes(&app, &["docs/holds.md:3"], &["lost", "bare"])?;
    put(&app, HOLDS, &moved.replace("for 48 hours", "for a day"))?;
    support::done(&app, &["wiki", "record", HOLDS])?;
    owes(&app, &[], &[])
}

#[test]
fn a_file_that_changed_is_owed_a_section_unless_a_recipe_wrote_it() -> Result<(), String> {
    let app = coding("explain-bare")?;
    support::done(
        &app,
        &[
            "make:entity",
            "Basket",
            "--field",
            "name:string:80",
            "--at",
            "2030_01_01_000000",
        ],
    )?;
    let spec = "bare entities/basket.entity.toml";
    let made = ["src/models/mod.rs", "src/models/basket", ".schema"];
    owes(
        &app,
        &[spec, "bare database/migrations/2030_01_01_000000"],
        &made,
    )?;

    // One line by hand beside the recipe's, in its file or in its region.
    let models = text(&app, "src/models/mod.rs")?;
    let bare = "bare src/models/mod.rs";
    put(&app, "src/models/mod.rs", &format!("{models}\n// Mine.\n"))?;
    owes(&app, &[bare], &[])?;
    put(
        &app,
        "src/models/mod.rs",
        &models.replace("// @generated:end", "// Mine.\n// @generated:end"),
    )?;
    owes(&app, &[bare], &[])?;
    put(&app, "src/models/mod.rs", &models)?;
    let generated = support::tree(&app)?
        .into_keys()
        .find(|path| path.starts_with("src/models/basket"))
        .ok_or("the recipe must write the model")?;
    let model = text(&app, &generated)?;
    put(&app, &generated, &format!("{model}\n// Mine.\n"))?;
    owes(&app, &[&format!("bare {generated}")], &[])?;
    put(&app, &generated, &model)?;

    // A label is no proof, and neither is git not knowing the file yet.
    put(&app, "src/services/mine.rs", "// @generated by a hand\n")?;
    owes(&app, &["bare src/services/mine.rs"], &[bare])?;

    // Named, it is the page's to explain; a recipe's file is not.
    let page =
        |path: &str| format!("# New\n\n<!-- explains\n{path}\n-->\n\nA basket has a name.\n");
    put(&app, "docs/new.md", &page("src/services/mine.rs"))?;
    support::done(&app, &["wiki", "record", "docs/new.md"])?;
    owes(&app, &[spec], &["src/services/mine.rs"])?;
    put(&app, "docs/new.md", &page(&generated))?;
    owes(&app, &["is what the recipe `entity` writes"], &[])?;
    workflow::held(
        &app,
        &["wiki", "record", "docs/new.md"],
        "is what the recipe `entity` writes",
    )
}

#[test]
fn an_app_takes_its_pages_up_as_it_goes() -> Result<(), String> {
    let app = workflow::committed("explain-older")?;
    hold(&app, "48")?;
    put(&app, "docs/old.md", "# Old\n\nA hold is 48 hours.\n")?;
    wall::save(&app, "as it was")?;
    // No page names a file yet, so none is owed, whatever changed.
    hold(&app, "24")?;
    let said = support::done(&app, &["wiki", "check"])?.stdout;
    if !said.starts_with("0 sections on 0 pages current; ") {
        return Err(format!(
            "the check must count what no section names: {said}"
        ));
    }
    // Words that were there before the file changed are no words on it.
    support::edit(
        &app,
        "docs/old.md",
        "# Old\n",
        "# Old\n\n<!-- explains src/services/hold.rs -->\n",
    )?;
    owes(&app, &["docs/old.md:1 \"Old\""], &[])?;
    hold(&app, "48")?;
    support::done(&app, &["wiki", "record", "docs/old.md"])?;
    owes(&app, &[], &[])
}

#[test]
fn what_is_seen_by_many_at_once_is_kept_once() -> Result<(), String> {
    let app = coding("explain-once")?;
    hold(&app, "24")?;
    support::edit(&app, HOLDS, "for 48 hours", "for 24 hours")?;
    let mut children = Vec::new();
    for _ in 0..20 {
        let child = Command::new(env!("CARGO_BIN_EXE_ignibyte"))
            .args(["wiki", "check"])
            .current_dir(&app)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| error.to_string())?;
        children.push(child);
    }
    for mut child in children {
        child.wait().map_err(|error| error.to_string())?;
    }
    support::done(&app, &["wf", "status"])?;
    let kept = text(&app, workflow::RECORD)?
        .matches("\"event\":\"explained\"")
        .count();
    if kept == 1 {
        Ok(())
    } else {
        Err(format!(
            "the record must keep the words once, and has them {kept} times"
        ))
    }
}

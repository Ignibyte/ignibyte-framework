//! `ignibyte wf wall`: a commit is held to the record it carries, whoever
//! wrote either, with the hooks asleep. Each planted commit breaks one
//! thing; the same hand's commit that breaks none is taken.

use std::fs;
use std::path::Path;
use std::path::PathBuf;

use crate::support;
use crate::workflow;

/// The run's spec, in the app.
pub(crate) const SPEC: &str = "specs/clear-the-list.spec.toml";

/// Writes `text` to `path` in `app`.
pub(crate) fn put(app: &Path, path: &str, text: &str) -> Result<(), String> {
    let file = app.join(path);
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    fs::write(&file, text).map_err(|error| format!("{path}: {error}"))
}

/// The text of `path` in `app`.
pub(crate) fn text(app: &Path, path: &str) -> Result<String, String> {
    fs::read_to_string(app.join(path)).map_err(|error| format!("{path}: {error}"))
}

/// Commits everything in `app`.
pub(crate) fn save(app: &Path, message: &str) -> Result<(), String> {
    workflow::git(app, &["add", "--all"])?;
    workflow::git(app, &["commit", "--quiet", "--message", message])
}

/// The value of `field` in the record `record`, where it is first told.
pub(crate) fn field(record: &str, name: &str) -> String {
    record
        .split_once(&format!("\"{name}\":\""))
        .and_then(|(_, after)| after.split('"').next())
        .unwrap_or_default()
        .to_owned()
}

/// The record of a run that passed `phases`, with the name, the base, the tree
/// and the promise of the real one `record`.
pub(crate) fn told(record: &str, phases: &[&str]) -> String {
    let tree = field(record, "tree");
    told_by(record, phases, |_| tree.clone())
}

/// The same, with the tree `tree` says each phase passed on.
pub(crate) fn told_by(record: &str, phases: &[&str], tree: impl Fn(&str) -> String) -> String {
    let begun = format!(
        "\"event\":\"begun\",\"run\":\"{}\",\"base\":\"{}\"",
        field(record, "run"),
        field(record, "base")
    );
    let passes: Vec<String> = phases
        .iter()
        .map(|phase| workflow::passed(phase, &tree(phase), &field(record, "promise")))
        .collect();
    let mut events = vec![begun.as_str()];
    events.extend(passes.iter().map(String::as_str));
    workflow::forged(&events)
}

/// Every phase, in order.
pub(crate) const WHOLE: [&str; 5] = ["plan", "code", "test", "document", "complete"];

/// An app named `name` whose run is planned on a changed model, and the
/// record's text. Its files are not committed. `extra` is done before plan
/// passes.
fn planned(
    name: &str,
    extra: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<(PathBuf, String), String> {
    let app = workflow::committed(name)?;
    let record = planned_in(&app, extra)?;
    Ok((app, record))
}

/// The same, in the app `app`, which is committed.
pub(crate) fn planned_in(
    app: &Path,
    extra: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<String, String> {
    support::done(app, &["wf", "start", workflow::NAME])?;
    workflow::spec(app)?;
    support::edit(app, "product/product.toml", "One person", "A person")?;
    extra(app)?;
    support::done(app, &["wf", "pass"])?;
    let record = text(app, workflow::RECORD)?;
    support::edit(app, SPEC, "state = \"open\"", "state = \"done\"")?;
    Ok(record)
}

/// Holds the wall's answer for the last commit of `app`: refused, with
/// `Some` text in its reason, or held, saying the text.
pub(crate) fn answers(app: &Path, wanted: Result<&str, &str>) -> Result<(), String> {
    match wanted {
        Err(reason) => support::refused(app, &["wf", "wall"], &["does not hold", reason]),
        Ok(said) => {
            let output = support::done(app, &["wf", "wall"])?.stdout;
            if output.contains(said) {
                Ok(())
            } else {
                Err(format!("the wall must say `{said}`: {output}"))
            }
        }
    }
}

#[test]
fn a_commit_is_held_to_its_run() -> Result<(), String> {
    let (app, record) = planned("wall-holds", |_| Ok(()))?;
    let begin = field(&record, "base");
    put(&app, workflow::RECORD, &told(&record, &WHOLE))?;
    save(&app, "the change")?;
    answers(&app, Ok("is the run `clear-the-list`, complete"))?;
    put(&app, "docs/a.md", "a\n")?;
    save(&app, "a document")?;
    answers(&app, Ok("changes nothing of the app"))?;
    // The working tree is not what is held.
    put(&app, "src/later.rs", "")?;
    let all = support::done(&app, &["wf", "wall", "--since", &begin])?.stdout;
    if all.lines().count() != 2 {
        return Err(format!("the wall must hold both commits: {all}"));
    }

    // The change undone, and then made again without a run: the old record
    // is of another commit.
    support::edit(&app, "product/product.toml", "A person", "One person")?;
    fs::remove_file(app.join("src/later.rs")).map_err(|error| error.to_string())?;
    save(&app, "undone")?;
    let none = "no completed run made it what it is";
    answers(&app, Err(none))?;
    support::edit(&app, "product/product.toml", "One person", "A person")?;
    save(&app, "made again")?;
    answers(&app, Err(none))?;
    support::refused(&app, &["wf", "wall", "--since", &begin], &[none])?;
    support::refused(&app, &["wf", "wall", "nowhere"], &["nowhere"])
}

#[test]
fn a_commit_whose_evidence_fails_is_refused() -> Result<(), String> {
    let nothing = |_: &Path| Ok(());

    let (app, _) = planned("wall-open", nothing)?;
    save(&app, "too soon")?;
    answers(&app, Err("the run `clear-the-list` is at `code`"))?;

    let (app, record) = planned("wall-skipped", nothing)?;
    let skipped = ["plan", "code", "document", "complete"];
    put(&app, workflow::RECORD, &told(&record, &skipped))?;
    save(&app, "a phase skipped")?;
    answers(&app, Err("`document` is out of order"))?;

    let (app, record) = planned("wall-more", nothing)?;
    put(&app, workflow::RECORD, &told(&record, &WHOLE))?;
    put(&app, "src/more.rs", "")?;
    save(&app, "more than was tested")?;
    answers(&app, Err("no completed run made it what it is"))?;

    let (app, record) = planned("wall-state", nothing)?;
    put(&app, workflow::RECORD, &told(&record, &WHOLE))?;
    support::edit(&app, SPEC, "state = \"done\"", "state = \"open\"")?;
    save(&app, "a spec left open")?;
    answers(&app, Err("is not done"))?;

    let (app, record) = planned("wall-promise", nothing)?;
    let other = record.replace(&field(&record, "promise"), "sha256:0");
    put(&app, workflow::RECORD, &told(&other, &WHOLE))?;
    save(&app, "another promise")?;
    answers(&app, Err("is not the one the run was planned with"))
}

#[test]
fn a_record_in_git_only_grows() -> Result<(), String> {
    let (app, record) = planned("wall-grows", |_| Ok(()))?;
    let whole = told(&record, &WHOLE);
    put(&app, workflow::RECORD, &whole)?;
    save(&app, "the change")?;
    let lost = "lost a line it had";
    put(
        &app,
        workflow::RECORD,
        &whole.replace("00:00:00Z", "00:00:01Z"),
    )?;
    save(&app, "the record edited")?;
    answers(&app, Err(lost))?;
    workflow::git(&app, &["reset", "--quiet", "--hard", "HEAD~1"])?;
    fs::remove_file(app.join(workflow::RECORD)).map_err(|error| error.to_string())?;
    save(&app, "the record gone")?;
    answers(&app, Err(lost))
}

#[test]
fn a_ruler_in_a_commit_is_one_its_spec_names() -> Result<(), String> {
    for (name, rulers, wanted) in [
        (
            "wall-ruler",
            "rulers = []",
            Err("rustfmt.toml measures the app and is changed"),
        ),
        (
            "wall-ruler-named",
            "rulers = [\"rustfmt.toml\"]",
            Ok("is the run `clear-the-list`, complete"),
        ),
    ] {
        let (app, record) = planned(name, |app| {
            let spec = text(app, SPEC)?;
            put(app, SPEC, &spec.replace("rulers = []", rulers))?;
            support::done(app, &["regenerate"]).map(|_| ())
        })?;
        let format = text(&app, "rustfmt.toml")?;
        put(&app, "rustfmt.toml", &format!("{format}# wider\n"))?;
        let tree = digest_of(&app)?;
        let other = record.replace(&field(&record, "tree"), &tree);
        put(&app, workflow::RECORD, &told(&other, &WHOLE))?;
        save(&app, "a ruler changed")?;
        answers(&app, wanted)?;
    }
    Ok(())
}

/// The digest the engine takes of the files in `app`, read from the plan of
/// a run begun and passed on a copy of them.
pub(crate) fn digest_of(app: &Path) -> Result<String, String> {
    let name = app.file_name().unwrap_or_default().to_string_lossy();
    let copy = support::scratch(&format!("{name}-digest"), app)?;
    let git = copy.join(".git");
    if git.exists() {
        fs::remove_dir_all(&git).map_err(|error| error.to_string())?;
    }
    for folder in ["runs", "specs"] {
        fs::remove_dir_all(copy.join(folder)).map_err(|error| error.to_string())?;
    }
    workflow::git(&copy, &["init", "--quiet"])?;
    save(&copy, "the same files")?;
    support::done(&copy, &["wf", "start", workflow::NAME])?;
    workflow::spec(&copy)?;
    support::done(&copy, &["wf", "pass"])?;
    Ok(field(&text(&copy, workflow::RECORD)?, "tree"))
}

#[test]
fn a_history_cut_short_is_refused() -> Result<(), String> {
    let app = workflow::committed("wall-whole")?;
    put(&app, "src/unseen.rs", "")?;
    save(&app, "no run")?;
    let home = app.with_file_name("wall-shallow");
    if home.exists() {
        fs::remove_dir_all(&home).map_err(|error| error.to_string())?;
    }
    let from = format!("file://{}", app.display());
    let to = home.display().to_string();
    workflow::git(&app, &["clone", "--quiet", "--depth", "1", &from, &to])?;
    support::refused(&home, &["wf", "wall"], &["its history is cut short"])
}
